//! Versioning of loops on a type test of the invariants they read (#1529,
//! #514).
//!
//! A loop may read a value defined before it, an *invariant*, in a way that
//! tests the value's type in every iteration:
//!
//! - [`crate::unbox_doubles()`] converts each operand of a double operation
//!   that is not a proven double by an [`InstructionKind::DoubleUnbox`] right
//!   before the operation, so a `^double` parameter's tag, pointer and type
//!   tests and its load run each time;
//! - `(count v)`, an [`InlineOp::Count`], tests the type of `v` before it
//!   reads a vector's count, and may call the runtime, which realizes a lazy
//!   sequence: the read cannot leave the loop as it is;
//! - `(nth v i)`, an [`InlineOp::Nth`], tests the pointer and the type of `v`
//!   before it reads a vector's element (#1532).
//!
//! [`version_invariant_reads`] versions each innermost loop of
//! [`crate::loop_shape::loop_frames`] with such reads by
//! [`crate::loop_version::version_loop`]. The preheader tests each invariant
//! with the type that makes its read unable to fail or change:
//! [`TypeTestKind::Double`] for an unboxed one, a boxed double, and
//! [`TypeTestKind::PersistentVector`] for a counted or indexed one, a
//! persistent vector, whose count never changes. When every test holds, the
//! block that enters the copy reads each unboxed or counted invariant once,
//! and the copy's reads of it become copies of that result. An indexed
//! invariant is a header parameter of the copy instead, so its vector fact
//! holds in every iteration, and the copy's reads of it become
//! [`InlineOp::VectorNth`], which test neither its pointer nor its type.
//! Otherwise the original loop runs unchanged. Any
//! other value then takes the original loop, whose reads are those of the
//! function before the pass, so a non-number still throws, and a sequence is
//! still counted, where and as it was.
//!
//! The pass only adds blocks, values and the tests. An invariant whose fact
//! excludes the tested type is not tested, a loop of more than
//! [`LOOP_LIMIT`] instructions is not copied, and a versioned loop and its
//! copy are never versioned again, so the function's code grows by at most
//! that bound per loop.

use crate::loop_shape::{loop_frames, LoopFrame};
use crate::loop_version::{version_loop, Versioning};
use crate::sccp::{analyze, Facts};
use crate::ssa_copy::BlockCopier;
use crate::{
    BlockId, Effects, Function, InlineOp, Instruction, InstructionKind, TypeSet, TypeTestKind,
    ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

/// The most instructions of a versioned loop, which bounds the code that
/// versioning duplicates.
const LOOP_LIMIT: usize = 128;

/// A read of a value that a type test makes unable to fail or change.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Read {
    /// An [`InstructionKind::DoubleUnbox`].
    Unbox,
    /// An [`InlineOp::Count`].
    Count,
    /// An [`InlineOp::Nth`], whose index varies: the copy keeps it, without
    /// the type test.
    Nth,
}

impl Read {
    /// The read `instruction` makes and the value it reads, if any.
    fn of(instruction: &Instruction) -> Option<(Self, ValueId)> {
        match &instruction.kind {
            InstructionKind::DoubleUnbox { value, .. } => Some((Self::Unbox, *value)),
            InstructionKind::InlineCall {
                op: InlineOp::Count,
                arguments,
            } => match arguments[..] {
                [value] => Some((Self::Count, value)),
                _ => None,
            },
            InstructionKind::InlineCall {
                op: InlineOp::Nth,
                arguments,
            } => match arguments[..] {
                [value, _] => Some((Self::Nth, value)),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether the copy's entering block reads the invariant once for every
    /// read of the copy.
    fn is_hoisted(self) -> bool {
        self != Self::Nth
    }

    /// The type test that makes the read unable to fail or change.
    fn test(self) -> TypeTestKind {
        match self {
            Self::Unbox => TypeTestKind::Double,
            Self::Count | Self::Nth => TypeTestKind::PersistentVector,
        }
    }

    /// The classes of values that pass [`Read::test`].
    fn classes(self) -> TypeSet {
        match self {
            Self::Unbox => TypeSet::DOUBLE,
            Self::Count | Self::Nth => TypeSet::VECTOR,
        }
    }
}

/// Versions every innermost loop of `function` that reads an invariant that
/// may pass its read's test, as the module documentation describes; returns
/// how many. A function with `try` regions or whose facts do not converge is
/// left unchanged. O(loops × analysis).
pub fn version_invariant_reads(function: &mut Function) -> usize {
    if !function.regions.is_empty() {
        return 0;
    }
    let mut seen = BTreeSet::new();
    let mut count = 0;
    loop {
        let facts = analyze(function);
        if !facts.converged() {
            return count;
        }
        let found = loop_frames(function, &seen).into_iter().find_map(|frame| {
            let reads = invariant_reads(function, &facts, &frame);
            (!reads.is_empty()).then_some((frame, reads))
        });
        let Some((frame, reads)) = found else {
            return count;
        };
        seen.insert(frame.header);
        seen.insert(version(function, &frame, &reads));
        count += 1;
    }
}

/// The first read of each kind in `frame` of each invariant that may pass the
/// read's test where the loop is entered, by the facts `facts`, in order;
/// empty when the loop exceeds [`LOOP_LIMIT`]. An invariant is tested for one
/// type: a later read that needs another stays.
fn invariant_reads(function: &Function, facts: &Facts, frame: &LoopFrame) -> Vec<Instruction> {
    let instructions: Vec<&Instruction> = function
        .blocks
        .iter()
        .filter(|block| frame.body.contains(&block.id))
        .flat_map(|block| &block.instructions)
        .collect();
    if instructions.len() > LOOP_LIMIT {
        return Vec::new();
    }
    let may_pass = |read: Read, value: ValueId| {
        facts
            .fact_in(frame.preheader, value)
            .is_some_and(|fact| !fact.types.intersection(read.classes()).is_empty())
    };
    let mut reads: Vec<Instruction> = Vec::new();
    for instruction in instructions {
        let Some((read, value)) = Read::of(instruction) else {
            continue;
        };
        let earlier: Vec<Read> = reads
            .iter()
            .filter_map(Read::of)
            .filter(|(_, other)| *other == value)
            .map(|(kind, _)| kind)
            .collect();
        let new = !earlier.contains(&read) && earlier.iter().all(|kind| kind.test() == read.test());
        if new && !frame.defined.contains(&value) && may_pass(read, value) {
            reads.push(instruction.clone());
        }
    }
    reads
}

/// Versions `frame` in `function` on the tests of the values that `reads`
/// read, reads each unboxed or counted one once where the copy is entered,
/// makes the copy's same reads of it copies, and its index reads of an
/// indexed one reads of a proven vector; returns the copy's header.
fn version(function: &mut Function, frame: &LoopFrame, reads: &[Instruction]) -> BlockId {
    let keys: Vec<(Read, ValueId)> = reads.iter().filter_map(Read::of).collect();
    let mut tested: Vec<(ValueId, TypeTestKind)> = Vec::new();
    for (read, value) in &keys {
        if !tested.iter().any(|(other, _)| other == value) {
            tested.push((*value, read.test()));
        }
    }
    let indexed: Vec<ValueId> = keys
        .iter()
        .filter(|(read, _)| !read.is_hoisted())
        .map(|(_, value)| *value)
        .collect();
    let versioning = Versioning {
        frame,
        tested: &tested,
        invariants: &indexed,
    };
    let versioned = version_loop(function, &versioning);
    let renamed: BTreeMap<ValueId, ValueId> = indexed
        .iter()
        .map(|value| (versioned.values[value], *value))
        .collect();
    let vectors: BTreeSet<ValueId> = renamed.keys().copied().collect();
    let mut copier = BlockCopier::new(function);
    let mut results: BTreeMap<(Read, ValueId), (ValueId, Instruction)> = BTreeMap::new();
    for (key, read) in keys.iter().zip(reads).filter(|(key, _)| key.0.is_hoisted()) {
        // INVARIANT: `Read::of` reads only instructions with a result.
        let like = read.result.expect("a read has a result");
        let result = copier.fresh_value(function, like);
        results.insert(*key, (result, read.clone()));
    }
    let entering = function
        .block_mut(versioned.entering)
        .expect("INVARIANT: version_loop adds the entering block");
    entering
        .instructions
        .extend(results.values().map(|(result, read)| Instruction {
            result: Some(*result),
            ..read.clone()
        }));
    let copies: BTreeSet<BlockId> = versioned.blocks.values().copied().collect();
    for block in &mut function.blocks {
        if copies.contains(&block.id) {
            reuse_reads(&mut block.instructions, &results, &renamed);
            prove_vector_reads(&mut block.instructions, &vectors);
        }
    }
    versioned.blocks[&frame.header]
}

/// Replaces each read in `instructions` that `results` holds, with the
/// representation of its first read, by a pure copy of that read's result.
/// A read of a header parameter of the copy in `renamed` is that of the
/// invariant it renames.
fn reuse_reads(
    instructions: &mut [Instruction],
    results: &BTreeMap<(Read, ValueId), (ValueId, Instruction)>,
    renamed: &BTreeMap<ValueId, ValueId>,
) {
    for instruction in instructions {
        let key = Read::of(instruction)
            .map(|(read, value)| (read, renamed.get(&value).copied().unwrap_or(value)));
        let Some((result, first)) = key.and_then(|key| results.get(&key)) else {
            continue;
        };
        if instruction.representation != first.representation {
            continue;
        }
        instruction.kind = InstructionKind::Copy(*result);
        instruction.effects = Effects::none();
    }
}

/// Makes each index read in `instructions` of one of `vectors`, values that
/// the copy's header proves persistent vectors, a read of a proven vector.
fn prove_vector_reads(instructions: &mut [Instruction], vectors: &BTreeSet<ValueId>) {
    for instruction in instructions {
        if let InstructionKind::InlineCall { op, arguments } = &mut instruction.kind {
            if *op == InlineOp::Nth && arguments.first().is_some_and(|v| vectors.contains(v)) {
                *op = InlineOp::VectorNth {
                    proven_index: false,
                };
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/invariant_version/mod.rs"]
mod tests;

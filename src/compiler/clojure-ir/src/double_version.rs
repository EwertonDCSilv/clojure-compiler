//! Versioning of loops on a double test of the invariants they unbox (#1529).
//!
//! [`crate::unbox_doubles()`] converts each operand of a double operation that
//! is not a proven double by an [`InstructionKind::DoubleUnbox`] right before
//! the operation. In a loop, a value defined before it, such as a `^double`
//! parameter, is then converted in every iteration: its tag, pointer and
//! type tests and its load run each time.
//!
//! [`version_invariant_doubles`] versions each innermost loop of
//! [`crate::loop_shape::loop_frames`] that unboxes such *invariants* with
//! [`crate::loop_version::version_loop`]. The preheader tests each one with
//! [`TypeTestKind::Double`]: when every one is a boxed double, the block that
//! enters the copy unboxes each one once, and the copy's unboxes of it
//! become copies of that double; otherwise the original loop runs
//! unchanged. A fixnum or another number then takes the original loop, whose
//! conversions are those of the function before the pass, so a non-number
//! still throws where and as it did.
//!
//! The pass only adds blocks, values and the tests: the copy's conversions
//! read the same double before the loop, where its test proved them unable
//! to fail. An invariant whose fact excludes a double is not tested, a loop
//! of more than [`LOOP_LIMIT`] instructions is not copied, and a versioned
//! loop and its copy are never versioned again, so the function's code
//! grows by at most that bound per loop.

use crate::loop_shape::{loop_frames, LoopFrame};
use crate::loop_version::{version_loop, Versioning};
use crate::sccp::{analyze, Facts};
use crate::ssa_copy::BlockCopier;
use crate::{
    BlockId, Effects, Function, Instruction, InstructionKind, Representation, TypeSet,
    TypeTestKind, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

/// The most instructions of a versioned loop, which bounds the code that
/// versioning duplicates.
const LOOP_LIMIT: usize = 128;

/// Versions every innermost loop of `function` that unboxes an invariant
/// that may be a double, as the module documentation describes; returns how
/// many. A function with `try` regions or whose facts do not converge is left
/// unchanged. O(loops × analysis).
pub fn version_invariant_doubles(function: &mut Function) -> usize {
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
            let unboxes = invariant_unboxes(function, &facts, &frame);
            (!unboxes.is_empty()).then_some((frame, unboxes))
        });
        let Some((frame, unboxes)) = found else {
            return count;
        };
        seen.insert(frame.header);
        seen.insert(version(function, &frame, &unboxes));
        count += 1;
    }
}

/// The first unbox in `frame` of each invariant that may be a double where
/// the loop is entered, by the facts `facts`, in order; empty when the loop
/// exceeds [`LOOP_LIMIT`].
fn invariant_unboxes(function: &Function, facts: &Facts, frame: &LoopFrame) -> Vec<Instruction> {
    let blocks = function
        .blocks
        .iter()
        .filter(|block| frame.body.contains(&block.id));
    let instructions: Vec<&Instruction> = blocks.flat_map(|block| &block.instructions).collect();
    if instructions.len() > LOOP_LIMIT {
        return Vec::new();
    }
    let may_be_double = |value: ValueId| {
        facts
            .fact_in(frame.preheader, value)
            .is_some_and(|fact| !fact.types.intersection(TypeSet::DOUBLE).is_empty())
    };
    let mut unboxes: Vec<Instruction> = Vec::new();
    for instruction in instructions {
        let InstructionKind::DoubleUnbox { value, .. } = instruction.kind else {
            continue;
        };
        let new = !unboxes.iter().any(|unbox| unboxed(unbox) == Some(value));
        if new && !frame.defined.contains(&value) && may_be_double(value) {
            unboxes.push(instruction.clone());
        }
    }
    unboxes
}

/// The tagged operand of the unbox `instruction`.
fn unboxed(instruction: &Instruction) -> Option<ValueId> {
    match instruction.kind {
        InstructionKind::DoubleUnbox { value, .. } => Some(value),
        _ => None,
    }
}

/// Versions `frame` in `function` on a double test of the operands of
/// `unboxes`, unboxes each one once where the copy is entered, and makes the
/// copy's unboxes of it copies; returns the copy's header.
fn version(function: &mut Function, frame: &LoopFrame, unboxes: &[Instruction]) -> BlockId {
    let tested: Vec<ValueId> = unboxes.iter().filter_map(unboxed).collect();
    let versioning = Versioning {
        frame,
        kind: TypeTestKind::Double,
        tested: &tested,
        invariants: &[],
    };
    let versioned = version_loop(function, &versioning);
    let mut copier = BlockCopier::new(function);
    let raw: BTreeMap<ValueId, ValueId> = tested
        .iter()
        .map(|value| {
            let fresh = copier.fresh_typed(function, Representation::DoubleUnboxed);
            (*value, fresh)
        })
        .collect();
    let entering = function
        .block_mut(versioned.entering)
        .expect("INVARIANT: version_loop adds the entering block");
    entering.instructions.extend(
        unboxes
            .iter()
            .zip(&tested)
            .map(|(unbox, value)| Instruction {
                result: Some(raw[value]),
                ..unbox.clone()
            }),
    );
    let copies: BTreeSet<BlockId> = versioned.blocks.values().copied().collect();
    for block in &mut function.blocks {
        if copies.contains(&block.id) {
            reuse_unboxed(&mut block.instructions, &raw);
        }
    }
    versioned.blocks[&frame.header]
}

/// Replaces each unbox in `instructions` of a value of `raw` by a pure copy
/// of its unboxed double.
fn reuse_unboxed(instructions: &mut [Instruction], raw: &BTreeMap<ValueId, ValueId>) {
    for instruction in instructions {
        let Some(double) = unboxed(instruction).and_then(|value| raw.get(&value)) else {
            continue;
        };
        instruction.kind = InstructionKind::Copy(*double);
        instruction.effects = Effects::none();
    }
}

#[cfg(test)]
#[path = "../tests/unit/double_version/mod.rs"]
mod tests;

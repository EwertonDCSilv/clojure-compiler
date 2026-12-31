//! Versioning of a region on one fixnum test of a value (#513).
//!
//! Each checked operation on a value that may be a fixnum tests the value's
//! tag, and its slow path rejoins the code after it, so the next checked use
//! tests the tag again: in `fib`, `(< n 2)`, `(- n 1)` and `(- n 2)` test `n`
//! three times. An SSA value never changes, so one test can prove the tag for
//! every use it dominates, but only along a path the slow paths do not join.
//! This is redundancy elimination over the dominator tree (*Engineering a
//! Compiler*, 2nd ed., §10.5.2) made possible by duplicating that region.
//!
//! [`version_fixnum_regions`] finds a checked use of a value `v` whose fact
//! may be a fixnum but is not proven one, and that dominates at least one
//! other checked use of `v`. Only uses whose other operands are proven
//! fixnums count, such as `(- v 1)`: their guard disappears entirely, while
//! `(< v w)` would still test `w`, which does not pay for the test. It splits the use's block before the use. The
//! head ends in a [`crate::TypeTestKind::Fixnum`] test of `v`; the tail and
//! the blocks the use's block dominates form the region. When the test holds,
//! the region runs with `v' = v` as its first instruction and every use of
//! `v` replaced by `v'`, which the SCCP proves a fixnum, so the checked
//! operations on it lose their tag guards. Otherwise, a copy of the region
//! runs with `v'' = v`, which the SCCP proves not a fixnum, so versioning the
//! function again changes nothing. A value defined in the region is used only
//! in blocks the region contains, by dominance, so no other block changes.
//!
//! Versioning applies only when it pays off and stays bounded: a region of
//! at most [`REGION_LIMIT`] instructions whose blocks end in branches,
//! returns or throws, and no block versioned twice, so a function at most
//! doubles. A region with a back edge out of it, to a loop header that
//! dominates the use, is not versioned: the test would run on every
//! iteration, and [`crate::version_counted_loops`] owns counted loops. A
//! function with `try` regions is left unchanged.

use crate::loop_shape::Cfg;
use crate::sccp::{analyze, Facts};
use crate::ssa_copy::{copy_of, is_copyable, rewrite_block, type_test, BlockCopier};
use crate::{
    Block, BlockId, Function, Instruction, InstructionKind, Representation, Terminator,
    TypeTestKind, UnaryOp, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

/// The most instructions of a versioned region, which bounds the code that
/// versioning duplicates.
const REGION_LIMIT: usize = 64;

/// A checked use of a value whose region is worth versioning.
struct Candidate {
    /// The block of the use.
    block: BlockId,
    /// The use's index in its block.
    index: usize,
    /// The value the region tests.
    value: ValueId,
    /// The blocks the use's block dominates, itself excluded.
    region: BTreeSet<BlockId>,
}

/// Versions the regions of `function` worth it, as the module documentation
/// describes; returns how many. O(regions × analysis).
pub fn version_fixnum_regions(function: &mut Function) -> usize {
    if !function.regions.is_empty() {
        return 0;
    }
    let mut versioned = BTreeSet::new();
    let mut rejected = BTreeSet::new();
    let mut count = 0;
    loop {
        let facts = analyze(function);
        if !facts.converged() {
            return count;
        }
        let Some(candidate) = find(function, &facts, &versioned, &rejected) else {
            return count;
        };
        match version_if_proven(function, &candidate) {
            Some(blocks) => {
                versioned.extend(blocks);
                count += 1;
            }
            None => {
                rejected.insert(candidate.value);
            }
        }
    }
}

/// The first candidate of `function`, in block and instruction order, outside
/// the `versioned` blocks and testing no `rejected` value.
fn find(
    function: &Function,
    facts: &Facts,
    versioned: &BTreeSet<BlockId>,
    rejected: &BTreeSet<ValueId>,
) -> Option<Candidate> {
    let cfg = Cfg::new(function)?;
    let uses = function
        .blocks
        .iter()
        .filter(|block| facts.is_executable(block.id) && !versioned.contains(&block.id))
        .flat_map(|block| {
            block
                .instructions
                .iter()
                .enumerate()
                .flat_map(move |(index, instruction)| {
                    checked_operands(instruction).map(move |value| (block, index, value))
                })
        });
    uses.filter(|(_, _, value)| !rejected.contains(value))
        .find_map(|(block, index, value)| candidate(&cfg, facts, versioned, (block, index, value)))
}

/// The candidate of the checked use of `value` at `index` of `block`, when
/// its region is worth versioning.
fn candidate(
    cfg: &Cfg<'_>,
    facts: &Facts,
    versioned: &BTreeSet<BlockId>,
    (block, index, value): (&Block, usize, ValueId),
) -> Option<Candidate> {
    let fact = facts.fact_in(block.id, value)?;
    if !fact.has_fixnum() || fact.is_fixnum() || !is_copyable(&block.terminator) {
        return None;
    }
    let mut region = cfg.region(block.id);
    region.remove(&block.id);
    let blocks: Vec<&Block> = cfg
        .function
        .blocks
        .iter()
        .filter(|other| region.contains(&other.id))
        .collect();
    let tail = &block.instructions[index..];
    let bounded = tail.len()
        + blocks
            .iter()
            .map(|other| other.instructions.len())
            .sum::<usize>()
        <= REGION_LIMIT;
    let copyable = blocks.iter().all(|other| is_copyable(&other.terminator));
    let acyclic = !loops_back(cfg, block, &blocks, &region);
    let fresh = region.is_disjoint(versioned);
    let uses = tail
        .iter()
        .chain(blocks.iter().flat_map(|other| &other.instructions))
        .filter(|instruction| loses_its_guard(facts, instruction, value))
        .count();
    (bounded && copyable && acyclic && fresh && uses >= 2).then_some(Candidate {
        block: block.id,
        index,
        value,
        region,
    })
}

/// Whether `instruction` is a checked use of `value` whose tag guard
/// disappears once `value` is proven a fixnum: every other operand is
/// already proven one, such as a fixnum constant. A use that keeps the guard
/// of another operand saves too little to pay for the test.
fn loses_its_guard(facts: &Facts, instruction: &Instruction, value: ValueId) -> bool {
    let mut operands = checked_operands(instruction).peekable();
    operands.peek().is_some()
        && checked_operands(instruction).any(|operand| operand == value)
        && operands.all(|operand| {
            operand == value || facts.fact(operand).is_some_and(|fact| fact.is_fixnum())
        })
}

/// Whether a block of the region of `block`, `block` included, has an edge
/// out of the region to a block that dominates `block`: a back edge of a loop
/// the region lies in, which would run the version's test on every
/// iteration.
fn loops_back(cfg: &Cfg<'_>, block: &Block, blocks: &[&Block], region: &BTreeSet<BlockId>) -> bool {
    std::iter::once(block)
        .chain(blocks.iter().copied())
        .flat_map(|other| other.terminator.successors())
        .any(|target| !region.contains(&target) && cfg.dominates(target, block.id))
}

/// The operands of `instruction` when it is a checked `inc`, `dec` or binary
/// operation, whose fast path tests their tags.
fn checked_operands(instruction: &Instruction) -> impl Iterator<Item = ValueId> {
    let checked = instruction.effects.may_safepoint()
        && matches!(
            instruction.kind,
            InstructionKind::Unary {
                op: UnaryOp::Inc | UnaryOp::Dec,
                ..
            } | InstructionKind::Binary { .. }
        );
    let operands = if checked {
        instruction.kind.operands()
    } else {
        Vec::new()
    };
    operands.into_iter()
}

/// Versions `candidate` in `function` when the facts then prove its value a
/// fixnum in the fast region; returns the blocks of both versions and of the
/// head, or `None` with `function` unchanged.
fn version_if_proven(function: &mut Function, candidate: &Candidate) -> Option<BTreeSet<BlockId>> {
    let original = function.clone();
    let (fast, blocks) = version(function, candidate);
    let proven = analyze(function)
        .fact(fast)
        .is_some_and(|fact| fact.is_fixnum());
    if !proven {
        *function = original;
    }
    proven.then_some(blocks)
}

/// Splits the block of `candidate` before its use, versions the region on the
/// fixnum test of its value, as the module documentation describes; returns
/// the fast region's copy of the value and every block of both versions.
fn version(function: &mut Function, candidate: &Candidate) -> (ValueId, BTreeSet<BlockId>) {
    let mut copier = BlockCopier::new(function);
    let tail = split(function, &mut copier, candidate);
    let mut region = candidate.region.clone();
    region.insert(tail);
    let originals = copier.rename(function, &region);
    let value = candidate.value;
    let representation = function.representations[&value];
    let fast = copier.fresh_value(function, value);
    let generic = copier.fresh_value(function, value);
    copier.values.insert(value, generic);
    let mut copies: Vec<Block> = originals.iter().map(|block| copier.copy(block)).collect();
    let generic_tail = copier.blocks[&tail];
    for copy in copies.iter_mut().filter(|copy| copy.id == generic_tail) {
        copy.instructions
            .insert(0, copy_of(generic, value, representation));
    }
    let to_fast = BTreeMap::from([(value, fast)]);
    for block in function
        .blocks
        .iter_mut()
        .filter(|block| region.contains(&block.id))
    {
        rewrite_block(block, &to_fast);
        if block.id == tail {
            block
                .instructions
                .insert(0, copy_of(fast, value, representation));
        }
    }
    let test = copier.fresh_typed(function, Representation::BooleanImmediate);
    // INVARIANT: `find` took the candidate's block from `function`.
    let head = function
        .block_mut(candidate.block)
        .expect("candidate block");
    head.instructions
        .push(type_test(TypeTestKind::Fixnum, test, value));
    head.terminator = Terminator::CondBranch {
        condition: test,
        then_target: tail,
        then_arguments: Vec::new(),
        else_target: generic_tail,
        else_arguments: Vec::new(),
    };
    let mut blocks: BTreeSet<BlockId> = copies.iter().map(|copy| copy.id).collect();
    blocks.extend(region);
    blocks.insert(candidate.block);
    function.blocks.extend(copies);
    (fast, blocks)
}

/// Moves the instructions of the candidate's block from its use on, and its
/// terminator, to a new block right after it; returns the new block.
fn split(function: &mut Function, copier: &mut BlockCopier, candidate: &Candidate) -> BlockId {
    let id = copier.fresh_block();
    // INVARIANT: `find` took the candidate's block from `function`.
    let position = function
        .blocks
        .iter()
        .position(|block| block.id == candidate.block)
        .expect("candidate block");
    let head = &mut function.blocks[position];
    let tail = Block {
        id,
        parameters: Vec::new(),
        instructions: head.instructions.split_off(candidate.index),
        terminator: std::mem::replace(&mut head.terminator, Terminator::Unreachable),
        region: None,
    };
    function.blocks.insert(position + 1, tail);
    id
}

#[cfg(test)]
#[path = "../tests/unit/tag_version/mod.rs"]
mod tests;

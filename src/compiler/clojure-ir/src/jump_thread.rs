//! Jump threading of short-circuit joins (#1529).
//!
//! `or` and `and` lower to a join block whose parameter receives either the
//! first test's value or the second's, and whose only work is a conditional
//! branch on that parameter. The first test's value then has two uses, so the
//! backend materializes it as a boolean, and the join tests its truth again.
//! [`thread_jumps`] sends each edge into such a join straight to the join's
//! targets:
//!
//! - an unconditional branch passing `x` becomes a conditional branch on `x`
//!   to the join's targets, the *hoist a branch* transformation of the
//!   `Clean` pass of *Engineering a Compiler*, 2nd ed., §10.2.2, with the
//!   join's parameter replaced by the edge's argument;
//! - the edge of a conditional branch on `c` that passes `c` itself goes to
//!   the join's target for that truth: the true edge to its true target, the
//!   false edge to its false target. This jump threading, which uses the
//!   truth the edge already knows, goes beyond `Clean`.
//!
//! A block with no instructions that branches on a value defined before it,
//! such as the second test of `(>= k 200)` that an `or` threaded into the
//! true edge of the first, is a join too: the edge of a conditional branch on
//! that same value goes to the target for its truth. An unconditional branch
//! into it stays, since threading it would only copy the test.
//!
//! Each threaded edge passes the join's target arguments with the join's
//! parameters replaced by the edge's arguments. The join's parameters must be
//! used only by its branch, so no block reads a parameter that its new
//! predecessors do not define. Every value the join's targets read is defined
//! in a block that dominates the join, and so its predecessors too. A join
//! that no edge enters any more is removed, with every other block that
//! becomes unreachable, so no block is left whose definitions no longer
//! dominate its uses. A function with `try` regions is left unchanged.

use crate::passes::remove_unreachable_blocks;
use crate::{Block, BlockId, Function, Terminator, ValueId};
use std::collections::BTreeMap;

/// What the branch of a [`Join`] tests.
#[derive(Clone, Copy)]
enum Condition {
    /// The parameter of this index.
    Parameter(usize),
    /// A value defined before the join.
    Outer(ValueId),
}

/// A block that only branches on one of its parameters or on a value defined
/// before it.
struct Join {
    id: BlockId,
    parameters: Vec<ValueId>,
    /// The branch condition.
    condition: Condition,
    /// The true target and its arguments.
    then: (BlockId, Vec<ValueId>),
    /// The false target and its arguments.
    otherwise: (BlockId, Vec<ValueId>),
}

impl Join {
    /// The target and arguments of the join's branch for `truth`, with the
    /// join's parameters replaced by `arguments`.
    fn target(&self, truth: bool, arguments: &[ValueId]) -> (BlockId, Vec<ValueId>) {
        let replacements: BTreeMap<ValueId, ValueId> = self
            .parameters
            .iter()
            .copied()
            .zip(arguments.iter().copied())
            .collect();
        let (target, values) = if truth { &self.then } else { &self.otherwise };
        let values = values
            .iter()
            .map(|value| replacements.get(value).copied().unwrap_or(*value))
            .collect();
        (*target, values)
    }

    /// The value the join's branch tests when an edge passes `arguments`.
    fn tested(&self, arguments: &[ValueId]) -> Option<ValueId> {
        match self.condition {
            Condition::Parameter(index) => arguments.get(index).copied(),
            Condition::Outer(value) => Some(value),
        }
    }
}

/// Threads every edge into a short-circuit join of `function`, as the module
/// documentation describes; returns how many edges. O(joins × blocks) per
/// round, and each round threads at least one edge.
pub fn thread_jumps(function: &mut Function) -> usize {
    if !function.regions.is_empty() {
        return 0;
    }
    let mut count = 0;
    // INVARIANT: an edge threads only forward to a join's target, which is
    // not the join; the bound stops a cycle of empty joins.
    for _ in 0..=function.blocks.len() {
        let threaded: usize = joins(function)
            .iter()
            .map(|join| thread_into(function, join))
            .sum();
        if threaded == 0 {
            break;
        }
        count += threaded;
    }
    if count > 0 {
        remove_unreachable_blocks(function);
    }
    count
}

/// The short-circuit joins of `function`: blocks other than the entry with
/// no instructions, ending in a branch to other blocks, whose parameters
/// nothing but that branch uses.
fn joins(function: &Function) -> Vec<Join> {
    let uses = use_counts(function);
    function
        .blocks
        .iter()
        .filter(|block| block.id != function.entry && block.instructions.is_empty())
        .filter_map(|block| join(block, &uses))
        .collect()
}

/// The join of `block`, when every use of each parameter, as `uses` counts
/// them, is in its branch.
fn join(block: &Block, uses: &BTreeMap<ValueId, usize>) -> Option<Join> {
    let Terminator::CondBranch {
        condition,
        then_target,
        then_arguments,
        else_target,
        else_arguments,
    } = &block.terminator
    else {
        return None;
    };
    let parameters: Vec<ValueId> = block.parameters.iter().map(|p| p.value).collect();
    let condition = match parameters.iter().position(|value| value == condition) {
        Some(index) => Condition::Parameter(index),
        None => Condition::Outer(*condition),
    };
    let own = block.terminator.operands();
    let private = parameters.iter().all(|value| {
        let here = own.iter().filter(|operand| *operand == value).count();
        uses.get(value).copied().unwrap_or(0) == here
    });
    let forward = *then_target != block.id && *else_target != block.id;
    (private && forward).then(|| Join {
        id: block.id,
        parameters,
        condition,
        then: (*then_target, then_arguments.clone()),
        otherwise: (*else_target, else_arguments.clone()),
    })
}

/// The number of uses of each value of `function`, by an instruction or a
/// terminator.
fn use_counts(function: &Function) -> BTreeMap<ValueId, usize> {
    let mut uses = BTreeMap::new();
    for block in &function.blocks {
        let instructions = block.instructions.iter().flat_map(|i| i.kind.operands());
        for value in instructions.chain(block.terminator.operands()) {
            *uses.entry(value).or_insert(0) += 1;
        }
    }
    uses
}

/// Threads the edges into `join` of every block of `function`; returns how
/// many.
fn thread_into(function: &mut Function, join: &Join) -> usize {
    function
        .blocks
        .iter_mut()
        .map(|block| thread_edges(&mut block.terminator, join))
        .sum()
}

/// Threads the edges of `terminator` into `join`; returns how many.
fn thread_edges(terminator: &mut Terminator, join: &Join) -> usize {
    match terminator {
        Terminator::Branch { target, arguments } if *target == join.id => {
            let Condition::Parameter(index) = join.condition else {
                return 0;
            };
            let condition = arguments[index];
            let (then_target, then_arguments) = join.target(true, arguments);
            let (else_target, else_arguments) = join.target(false, arguments);
            *terminator = Terminator::CondBranch {
                condition,
                then_target,
                then_arguments,
                else_target,
                else_arguments,
            };
            1
        }
        Terminator::CondBranch {
            condition,
            then_target,
            then_arguments,
            else_target,
            else_arguments,
        } => {
            let then = thread_edge((then_target, then_arguments), *condition, join, true);
            let otherwise = thread_edge((else_target, else_arguments), *condition, join, false);
            usize::from(then) + usize::from(otherwise)
        }
        _ => 0,
    }
}

/// Threads one edge of a conditional branch on `condition`, taken when it
/// has `truth`, when it enters `join` whose branch then tests `condition`;
/// returns whether it did.
fn thread_edge(
    (target, arguments): (&mut BlockId, &mut Vec<ValueId>),
    condition: ValueId,
    join: &Join,
    truth: bool,
) -> bool {
    if *target != join.id || join.tested(arguments) != Some(condition) {
        return false;
    }
    let (threaded, values) = join.target(truth, arguments);
    *target = threaded;
    *arguments = values;
    true
}

#[cfg(test)]
#[path = "../tests/unit/jump_thread/mod.rs"]
mod tests;

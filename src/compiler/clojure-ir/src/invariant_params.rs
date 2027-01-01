//! Removal of block parameters that always hold one value.
//!
//! A `recur` that passes a loop parameter unchanged, such as `f` and `v` in
//! `(recur f (f acc x) v (inc i))`, makes the loop header's parameter a
//! trivial phi: on every edge it receives either itself or one other value
//! `x`. Such a parameter is `x` (Braun et al., "Simple and Efficient
//! Construction of Static Single Assignment Form", 2013, section 3.1).
//! [`forward_invariant_parameters`] removes it, with the argument of each
//! incoming edge, and replaces its uses with `x`.
//!
//! INVARIANT: every path from the entry first reaches the block through an
//! edge that passes `x`, because an edge that passes the parameter itself
//! leaves a block the parameter's block dominates. So the definition of `x`
//! dominates the block and each replaced use.
//!
//! Only blocks with at least two incoming edges, each passing explicit
//! arguments, qualify: joins and loop headers, where a phi merges values. A
//! method block of the arity dispatch or an invoke's successor keeps its
//! parameters, and so does a block with one predecessor: its parameters are
//! copies, and renaming them gives Cranelift a different register
//! allocation for the same code, measured worse in tight recursive loops
//! (#1535). The parameter and `x` must have the same representation, so
//! no use sees a different one. The integral pipeline runs the pass before
//! root planning: an invariant loop value is then defined outside the loop,
//! so root placement stores it once before the loop instead of at each
//! safepoint in it.

use crate::{BlockId, Function, Terminator, ValueId};
use std::collections::{BTreeMap, BTreeSet};

/// A block parameter found trivial: its block, its position, and the one
/// value it holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Trivial {
    block: BlockId,
    index: usize,
    parameter: ValueId,
    value: ValueId,
}

/// Removes every block parameter of `function` that receives only itself
/// or one other value of its representation, until none is left; returns
/// how many it removed.
pub fn forward_invariant_parameters(function: &mut Function) -> usize {
    let mut removed = 0;
    loop {
        let trivial = independent(trivial_parameters(function));
        if trivial.is_empty() {
            return removed;
        }
        removed += trivial.len();
        remove_parameters(function, &trivial);
    }
}

/// The `trivial` parameters whose value is not itself one of them, so one
/// round never replaces a value it also removes. A later round removes the
/// others; a cycle of parameters that only hold each other, which only
/// unreachable code has, is left as is.
fn independent(mut trivial: Vec<Trivial>) -> Vec<Trivial> {
    let removed: BTreeSet<ValueId> = trivial.iter().map(|found| found.parameter).collect();
    trivial.retain(|found| !removed.contains(&found.value));
    trivial
}

/// The trivial parameters of every block but the entry with at least two
/// incoming edges, which all pass explicit arguments.
fn trivial_parameters(function: &Function) -> Vec<Trivial> {
    let incoming = incoming_arguments(function);
    let mut trivial = Vec::new();
    for block in &function.blocks {
        let Some(Some(edges)) = incoming.get(&block.id) else {
            continue;
        };
        if edges.len() < 2 {
            continue;
        }
        if block.id == function.entry {
            continue;
        }
        for (index, parameter) in block.parameters.iter().enumerate() {
            let Some(value) = single_value(edges, index, parameter.value) else {
                continue;
            };
            if function.representations.get(&value) == Some(&parameter.representation) {
                trivial.push(Trivial {
                    block: block.id,
                    index,
                    parameter: parameter.value,
                    value,
                });
            }
        }
    }
    trivial
}

/// The one value other than `parameter` that the edges pass at `index`, if
/// there is exactly one.
fn single_value(edges: &[Vec<ValueId>], index: usize, parameter: ValueId) -> Option<ValueId> {
    let values: BTreeSet<ValueId> = edges
        .iter()
        .filter_map(|arguments| arguments.get(index).copied())
        .filter(|value| *value != parameter)
        .collect();
    let mut values = values.into_iter();
    match (values.next(), values.next()) {
        (Some(value), None) => Some(value),
        _ => None,
    }
}

/// The arguments of each edge into each block, or `None` for a block that
/// an edge without explicit arguments also reaches.
fn incoming_arguments(function: &Function) -> BTreeMap<BlockId, Option<Vec<Vec<ValueId>>>> {
    let mut incoming: BTreeMap<BlockId, Option<Vec<Vec<ValueId>>>> = BTreeMap::new();
    for block in &function.blocks {
        let explicit = block.terminator.argument_edges();
        for (target, arguments) in &explicit {
            if let Some(edges) = incoming.entry(*target).or_insert_with(|| Some(Vec::new())) {
                edges.push(arguments.to_vec());
            }
        }
        if explicit.is_empty() {
            for target in block.terminator.successors() {
                incoming.insert(target, None);
            }
        }
    }
    incoming
}

/// Removes the `trivial` parameters, with their incoming arguments, and
/// replaces their uses with the value each holds.
fn remove_parameters(function: &mut Function, trivial: &[Trivial]) {
    let mut positions: BTreeMap<BlockId, Vec<usize>> = BTreeMap::new();
    for found in trivial {
        positions.entry(found.block).or_default().push(found.index);
    }
    for block in &mut function.blocks {
        drop_edge_arguments(&mut block.terminator, &positions);
        if let Some(indices) = positions.get(&block.id) {
            block.parameters = retained(std::mem::take(&mut block.parameters), indices);
        }
    }
    let replacements: BTreeMap<ValueId, ValueId> = trivial
        .iter()
        .map(|found| (found.parameter, found.value))
        .collect();
    for block in &mut function.blocks {
        crate::ssa_copy::rewrite_block(block, &replacements);
    }
    for parameter in replacements.keys() {
        function.representations.remove(parameter);
    }
}

/// Removes, from each explicit edge of `terminator`, the arguments at the
/// removed `positions` of its target.
fn drop_edge_arguments(terminator: &mut Terminator, positions: &BTreeMap<BlockId, Vec<usize>>) {
    let drop = |target: BlockId, arguments: &mut Vec<ValueId>| {
        if let Some(indices) = positions.get(&target) {
            *arguments = retained(std::mem::take(arguments), indices);
        }
    };
    match terminator {
        Terminator::Branch { target, arguments } => drop(*target, arguments),
        Terminator::CondBranch {
            then_target,
            then_arguments,
            else_target,
            else_arguments,
            ..
        } => {
            drop(*then_target, then_arguments);
            drop(*else_target, else_arguments);
        }
        _ => {}
    }
}

/// `items` without those at `indices`.
fn retained<T>(items: Vec<T>, indices: &[usize]) -> Vec<T> {
    items
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !indices.contains(index))
        .map(|(_, item)| item)
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/invariant_params/mod.rs"]
mod tests;

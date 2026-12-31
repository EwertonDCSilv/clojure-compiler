//! Versioning of counted loops on a fixnum test (#1164).
//!
//! [`version_counted_loops`] copies each counted loop of
//! [`crate::loop_shape`]. The preheader then tests its tested values with
//! [`crate::TypeTestKind::Fixnum`]: when every one is a fixnum, the copy runs,
//! otherwise the original loop runs unchanged. In the copy, the tested values
//! the loop uses are parameters of the header that every back edge passes on.
//! The SCCP of [`crate::sccp`] then knows them as fixnums in every iteration.
//! With the bound's interval on the true edge of the loop test, it proves the
//! counter and its step fixnums, so [`crate::propagate_facts`] narrows them
//! and drops the step's overflow check.
//!
//! Each exit that receives values of the loop gets a parameter per value,
//! passed by the exit's edge from either copy, and the blocks it dominates
//! use the parameter instead (SSA repair).
//!
//! The pass only adds blocks, values and the tests: both copies compute what
//! the original computed, so the function's behavior is unchanged. A versioned
//! header and its copy are never versioned again. A copy whose counter the
//! facts still do not prove a fixnum, such as one stepped by 3 below a
//! parameter, which may pass `FIXNUM_MAX`, is undone: it would only grow the
//! code.

use crate::loop_shape::{counted_loops, CountedLoop, Exit};
use crate::sccp::analyze;
use crate::ssa_copy::{copy_of, extend_edges, fixnum_test, rewrite_block, BlockCopier};
use crate::{Block, BlockId, BlockParam, Function, Representation, Terminator, ValueId};
use std::collections::{BTreeMap, BTreeSet};

/// Versions every counted loop of `function` worth it, as the module
/// documentation describes; returns how many. A function with `try` regions
/// or whose facts do not converge is left unchanged. O(loops × analysis).
pub fn version_counted_loops(function: &mut Function) -> usize {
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
        let Some(found) = counted_loops(function, &facts, &seen).into_iter().next() else {
            return count;
        };
        seen.insert(found.header);
        if let Some(copy) = version_if_proven(function, &found) {
            seen.insert(copy);
            count += 1;
        }
    }
}

/// Versions `found` in `function` when the facts then prove the counter of
/// the copy a fixnum; returns the copy's header, or `None` with `function`
/// unchanged.
fn version_if_proven(function: &mut Function, found: &CountedLoop) -> Option<BlockId> {
    let original = function.clone();
    let (header, counter) = Versioner::new(function, found).version(function);
    let proven = analyze(function)
        .fact(counter)
        .is_some_and(|fact| fact.is_fixnum());
    if !proven {
        *function = original;
    }
    proven.then_some(header)
}

/// The renaming of one loop into its copy.
struct Versioner<'l> {
    found: &'l CountedLoop,
    /// Each value of the loop, and each tested value it uses, to its copy.
    copier: BlockCopier,
}

impl<'l> Versioner<'l> {
    /// The renaming of `found` in `function`, with fresh identifiers.
    fn new(function: &Function, found: &'l CountedLoop) -> Self {
        Self {
            found,
            copier: BlockCopier::new(function),
        }
    }

    /// Versions the loop in `function`; returns the header and the counter of
    /// the copy.
    fn version(mut self, function: &mut Function) -> (BlockId, ValueId) {
        for exit in &self.found.exits {
            self.repair_exit(function, exit);
        }
        let originals = self.copier.rename(function, &self.found.body);
        for value in &self.found.invariants {
            let copy = self.copier.fresh_value(function, *value);
            self.copier.values.insert(*value, copy);
        }
        let copies: Vec<Block> = originals
            .iter()
            .map(|block| self.copy(function, block))
            .collect();
        function.blocks.extend(copies);
        self.dispatch(function);
        (
            self.copier.blocks[&self.found.header],
            self.copier.values[&self.found.counter],
        )
    }

    /// Gives `exit` a parameter per value of the loop it receives, passed by
    /// its edge from the loop, and makes its region use the parameters.
    fn repair_exit(&mut self, function: &mut Function, exit: &Exit) {
        let parameters: Vec<ValueId> = exit
            .values
            .iter()
            .map(|value| self.copier.fresh_value(function, *value))
            .collect();
        let replacements: BTreeMap<ValueId, ValueId> = exit
            .values
            .iter()
            .copied()
            .zip(parameters.iter().copied())
            .collect();
        for block in &mut function.blocks {
            if block.id == exit.from {
                extend_edges(&mut block.terminator, exit.target, &exit.values);
            }
            if block.id == exit.target {
                block
                    .parameters
                    .extend(parameters.iter().map(|value| BlockParam {
                        value: *value,
                        representation: function.representations[value],
                    }));
            }
            if exit.region.contains(&block.id) {
                rewrite_block(block, &replacements);
            }
        }
    }

    /// The copy of the loop block `block`, with the invariants as extra
    /// header parameters and back-edge arguments.
    fn copy(&self, function: &Function, block: &Block) -> Block {
        let mut copy = self.copier.copy(block);
        let values = &self.copier.values;
        if block.id == self.found.header {
            copy.parameters
                .extend(self.found.invariants.iter().map(|value| BlockParam {
                    value: values[value],
                    representation: function.representations[&values[value]],
                }));
        }
        let header = self.copier.blocks[&self.found.header];
        let invariants: Vec<ValueId> = self
            .found
            .invariants
            .iter()
            .map(|value| values[value])
            .collect();
        extend_edges(&mut copy.terminator, header, &invariants);
        copy
    }

    /// Replaces the preheader's branch by the fixnum tests: each failing one
    /// enters the original loop, and their success the block that enters the
    /// copy with fixnum-proven copies of the tested values.
    fn dispatch(&mut self, function: &mut Function) {
        let found = self.found;
        let preheader = function.block(found.preheader).expect("preheader");
        let Terminator::Branch { arguments, .. } = preheader.terminator.clone() else {
            unreachable!("INVARIANT: loop_shape requires a branch in the preheader");
        };
        let tests: Vec<BlockId> = found
            .tested
            .iter()
            .skip(1)
            .map(|_| self.copier.fresh_block())
            .collect();
        let enter = self.copier.fresh_block();
        let proven: BTreeMap<ValueId, ValueId> = found
            .tested
            .iter()
            .map(|value| (*value, self.copier.fresh_value(function, *value)))
            .collect();
        let tested_in: Vec<BlockId> = std::iter::once(found.preheader)
            .chain(tests.iter().copied())
            .collect();
        let next: Vec<BlockId> = tests
            .iter()
            .copied()
            .chain(std::iter::once(enter))
            .collect();
        let mut added = Vec::new();
        for ((block, value), then_target) in tested_in.iter().zip(&found.tested).zip(&next) {
            let test = self
                .copier
                .fresh_typed(function, Representation::BooleanImmediate);
            let instruction = fixnum_test(test, *value);
            let terminator = Terminator::CondBranch {
                condition: test,
                then_target: *then_target,
                then_arguments: Vec::new(),
                else_target: found.header,
                else_arguments: arguments.clone(),
            };
            if *block == found.preheader {
                let preheader = function.block_mut(*block).expect("preheader");
                preheader.instructions.push(instruction);
                preheader.terminator = terminator;
            } else {
                added.push(Block {
                    id: *block,
                    parameters: Vec::new(),
                    instructions: vec![instruction],
                    terminator,
                    region: None,
                });
            }
        }
        added.push(self.entering(function, enter, &arguments, &proven));
        function.blocks.extend(added);
    }

    /// The block `id` that copies each tested value, where its test holds, and
    /// enters the copy of the loop with `arguments` and the invariants.
    fn entering(
        &self,
        function: &Function,
        id: BlockId,
        arguments: &[ValueId],
        proven: &BTreeMap<ValueId, ValueId>,
    ) -> Block {
        let instructions = self
            .found
            .tested
            .iter()
            .map(|value| {
                copy_of(
                    proven[value],
                    *value,
                    function.representations[&proven[value]],
                )
            })
            .collect();
        let rename = |value: &ValueId| proven.get(value).copied().unwrap_or(*value);
        let mut entered: Vec<ValueId> = arguments.iter().map(rename).collect();
        entered.extend(self.found.invariants.iter().map(rename));
        Block {
            id,
            parameters: Vec::new(),
            instructions,
            terminator: Terminator::Branch {
                target: self.copier.blocks[&self.found.header],
                arguments: entered,
            },
            region: None,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/loop_version/mod.rs"]
mod tests;

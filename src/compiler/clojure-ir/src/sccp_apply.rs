//! Uses of the SCCP facts (#1163) and their verifier.
//!
//! [`propagate_facts`] rewrites a function with the facts of
//! [`crate::sccp::analyze`]:
//!
//! - a conditional branch with one executable edge becomes a branch, and the
//!   blocks no edge reaches any more are removed;
//! - a fixnum guard on a value that is always a fixnum is removed;
//! - a copy, checked operation or block parameter that is always a fixnum gets
//!   the `FixnumTagged` representation. The backend then drops the tag checks
//!   of the operations that use it, and the root planner gives it no slot, as
//!   for any immediate. Checked arithmetic keeps its overflow check.
//!
//! [`verify_facts`] recomputes the facts and rejects a fixnum representation of
//! a copy, checked operation or block parameter that no fact justifies: a
//! removed guard without a proof.
//!
//! INVARIANT: a block parameter is narrowed only when every edge that enters
//! its block passes arguments, and each argument is a `FixnumTagged` value, as
//! the verifier's representation rule for block arguments requires.

use crate::passes::remove_unreachable_blocks;
use crate::sccp::{analyze, Facts};
use crate::sccp_transfer::is_computed;
use crate::{
    Block, BlockId, Function, GuardKind, InstructionKind, Representation, Terminator, ValueId,
    VerifyError,
};
use std::collections::{BTreeMap, BTreeSet};

/// What [`propagate_facts`] changed.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FactReport {
    /// Conditional branches that became branches.
    pub decided_branches: usize,
    /// Blocks removed as unreachable afterwards.
    pub removed_blocks: usize,
    /// Fixnum guards removed.
    pub removed_guards: usize,
    /// Values given the `FixnumTagged` representation.
    pub narrowed_values: usize,
}

/// Applies the facts of `function` as the module documentation describes; a
/// function whose analysis does not converge is left unchanged.
pub fn propagate_facts(function: &mut Function) -> FactReport {
    let facts = analyze(function);
    let mut report = FactReport::default();
    if !facts.converged() {
        return report;
    }
    report.decided_branches = decide_branches(function, &facts);
    report.removed_blocks = remove_unreachable_blocks(function);
    report.removed_guards = remove_guards(function, &facts);
    report.narrowed_values = narrow(function, &facts);
    report
}

/// Replaces each executable conditional branch with one executable edge by a
/// branch along it; returns how many.
fn decide_branches(function: &mut Function, facts: &Facts) -> usize {
    let mut decided = 0;
    for block in &mut function.blocks {
        if !facts.is_executable(block.id) {
            continue;
        }
        let Terminator::CondBranch {
            then_target,
            then_arguments,
            else_target,
            else_arguments,
            ..
        } = &block.terminator
        else {
            continue;
        };
        let replacement = match (
            facts.edge_executable(block.id, 0),
            facts.edge_executable(block.id, 1),
        ) {
            (true, false) => (*then_target, then_arguments.clone()),
            (false, true) => (*else_target, else_arguments.clone()),
            _ => continue,
        };
        block.terminator = Terminator::Branch {
            target: replacement.0,
            arguments: replacement.1,
        };
        decided += 1;
    }
    decided
}

/// Removes each fixnum guard whose value is always a fixnum in its block;
/// returns how many.
fn remove_guards(function: &mut Function, facts: &Facts) -> usize {
    let mut removed = 0;
    for block in &mut function.blocks {
        let id = block.id;
        let before = block.instructions.len();
        block
            .instructions
            .retain(|instruction| match instruction.kind {
                InstructionKind::Guard {
                    kind: GuardKind::IsFixnum,
                    value,
                } => !facts
                    .fact_in(id, value)
                    .is_some_and(|fact| fact.is_fixnum()),
                _ => true,
            });
        removed += before - block.instructions.len();
    }
    removed
}

/// Gives the `FixnumTagged` representation to the values the facts prove
/// fixnums; returns how many changed.
fn narrow(function: &mut Function, facts: &Facts) -> usize {
    let entering = entering_arguments(function);
    let mut narrowed = narrowable(function, facts, &entering);
    loop {
        let rejected: Vec<ValueId> = parameter_arguments(function, &entering)
            .into_iter()
            .filter(|(parameter, arguments)| {
                narrowed.contains(parameter)
                    && !arguments.iter().all(|argument| {
                        narrowed.contains(argument)
                            || function.representations.get(argument)
                                == Some(&Representation::FixnumTagged)
                    })
            })
            .map(|(parameter, _)| parameter)
            .collect();
        if rejected.is_empty() {
            break;
        }
        rejected.iter().for_each(|parameter| {
            narrowed.remove(parameter);
        });
    }
    set_fixnum(function, &narrowed);
    narrowed.len()
}

/// The values whose kind computes their fact, whose representation is
/// unknown-tagged, and whose fact is a fixnum, with the parameters of blocks
/// that only argument edges enter.
fn narrowable(
    function: &Function,
    facts: &Facts,
    entering: &BTreeMap<BlockId, Option<Vec<Vec<ValueId>>>>,
) -> BTreeSet<ValueId> {
    let fixnum = |value: ValueId| {
        function.representations.get(&value) == Some(&Representation::UnknownTagged)
            && facts.fact(value).is_some_and(|fact| fact.is_fixnum())
    };
    let mut values = BTreeSet::new();
    for block in &function.blocks {
        if matches!(entering.get(&block.id), Some(Some(_))) {
            values.extend(
                block
                    .parameters
                    .iter()
                    .map(|parameter| parameter.value)
                    .filter(|value| fixnum(*value)),
            );
        }
        values.extend(
            block
                .instructions
                .iter()
                .filter(|instruction| is_computed(&instruction.kind))
                .filter_map(|instruction| instruction.result)
                .filter(|value| fixnum(*value)),
        );
    }
    values
}

/// For each block other than the entry, the argument lists of the edges that
/// enter it, or `None` when an edge binds its parameters otherwise, such as a
/// call result or an arity dispatch.
fn entering_arguments(function: &Function) -> BTreeMap<BlockId, Option<Vec<Vec<ValueId>>>> {
    let mut entering: BTreeMap<BlockId, Option<Vec<Vec<ValueId>>>> = BTreeMap::new();
    entering.insert(function.entry, None);
    for block in &function.blocks {
        let passes_arguments = matches!(
            block.terminator,
            Terminator::Branch { .. } | Terminator::CondBranch { .. }
        );
        for (target, arguments) in block.terminator.argument_edges() {
            if let Some(lists) = entering.entry(target).or_insert(Some(Vec::new())) {
                lists.push(arguments.to_vec());
            }
        }
        if !passes_arguments {
            for target in block.terminator.successors() {
                entering.insert(target, None);
            }
        }
    }
    entering
}

/// Each parameter of a block that only argument edges enter, with the
/// arguments those edges pass it.
fn parameter_arguments(
    function: &Function,
    entering: &BTreeMap<BlockId, Option<Vec<Vec<ValueId>>>>,
) -> Vec<(ValueId, Vec<ValueId>)> {
    let mut pairs = Vec::new();
    for block in &function.blocks {
        let Some(Some(lists)) = entering.get(&block.id) else {
            continue;
        };
        for (index, parameter) in block.parameters.iter().enumerate() {
            let arguments = lists
                .iter()
                .filter_map(|list| list.get(index).copied())
                .collect();
            pairs.push((parameter.value, arguments));
        }
    }
    pairs
}

/// Gives every value of `values` the `FixnumTagged` representation, in the
/// table and at its definition.
fn set_fixnum(function: &mut Function, values: &BTreeSet<ValueId>) {
    for value in values {
        function
            .representations
            .insert(*value, Representation::FixnumTagged);
    }
    for block in &mut function.blocks {
        for parameter in &mut block.parameters {
            if values.contains(&parameter.value) {
                parameter.representation = Representation::FixnumTagged;
            }
        }
        for instruction in &mut block.instructions {
            if instruction
                .result
                .is_some_and(|value| values.contains(&value))
            {
                instruction.representation = Some(Representation::FixnumTagged);
            }
        }
    }
}

/// Error unless every copy, checked operation and block parameter of
/// `function` with the `FixnumTagged` representation is a fixnum by the
/// facts: that representation lets the backend drop its tag guards. An
/// unboxed result has its own rule (#516).
///
/// # Errors
///
/// A [`VerifyError`] naming the first such value without a justifying fact,
/// or one when the analysis does not converge.
pub fn verify_facts(function: &Function) -> Result<(), VerifyError> {
    let facts = analyze(function);
    if !facts.converged() {
        return Err(VerifyError::new(format!(
            "{}: a análise de fatos não convergiu",
            function.name
        )));
    }
    let entering = entering_arguments(function);
    for block in &function.blocks {
        if facts.is_executable(block.id) {
            verify_block(function, block, &facts, &entering)?;
        }
    }
    Ok(())
}

/// [`verify_facts`] for one executable block.
fn verify_block(
    function: &Function,
    block: &Block,
    facts: &Facts,
    entering: &BTreeMap<BlockId, Option<Vec<Vec<ValueId>>>>,
) -> Result<(), VerifyError> {
    let parameters = block
        .parameters
        .iter()
        .filter(|_| matches!(entering.get(&block.id), Some(Some(_))))
        .map(|parameter| (parameter.value, Some(parameter.representation)));
    let computed = block
        .instructions
        .iter()
        .filter(|instruction| is_computed(&instruction.kind))
        .filter_map(|instruction| {
            instruction
                .result
                .map(|value| (value, instruction.representation))
        });
    for (value, representation) in parameters.chain(computed) {
        let fixnum = representation == Some(Representation::FixnumTagged);
        if fixnum && !facts.fact(value).is_some_and(|fact| fact.is_fixnum()) {
            return Err(VerifyError::new(format!(
                "{}: v{} é fixnum sem fato que o justifique (guard removido sem prova)",
                function.name, value.0
            )));
        }
    }
    Ok(())
}

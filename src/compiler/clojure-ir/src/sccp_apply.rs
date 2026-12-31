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
//!   for any immediate;
//! - checked `inc`, `dec`, `+` or `-` whose result is then `FixnumTagged`
//!   cannot overflow, since an overflow gives a boxed long: it loses its
//!   effects, so it is no safepoint, and the backend emits it without the
//!   overflow check and its slow path (#1164);
//! - the index read of a proven vector whose index is a fixnum is marked so,
//!   and the backend drops the index's tag test (#1532).
//!
//! [`verify_facts`] recomputes the facts and rejects a fixnum representation of
//! a copy, checked operation or block parameter that no fact justifies: a
//! removed guard without a proof. It also rejects checked arithmetic without
//! `MAY_SAFEPOINT` unless its result and operands are fixnum-represented, and
//! an index read of a proven vector whose vector or marked index no fact
//! justifies.
//!
//! INVARIANT: a block parameter is narrowed only when every edge that enters
//! its block passes arguments, and each argument is a `FixnumTagged` value, as
//! the verifier's representation rule for block arguments requires.

use crate::passes::remove_unreachable_blocks;
use crate::sccp::{analyze, Facts};
use crate::sccp_transfer::is_computed;
use crate::vector_reads::{prove_indices, verify_vector_reads};
use crate::{
    BinaryOp, Block, BlockId, Effects, Function, GuardKind, Instruction, InstructionKind,
    Representation, Terminator, UnaryOp, ValueId, VerifyError,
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
    /// Checked arithmetic proven free of overflow, which lost its effects.
    pub exact_operations: usize,
    /// Index reads of proven vectors whose index is proven a fixnum (#1532).
    pub proven_indices: usize,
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
    report.exact_operations = make_exact(function);
    report.proven_indices = prove_indices(function, &facts);
    report
}

/// Whether `kind` is checked `inc`, `dec`, `+` or `-`, which the backend can
/// emit without an overflow check.
fn is_additive(kind: &InstructionKind) -> bool {
    matches!(
        kind,
        InstructionKind::Unary {
            op: UnaryOp::Inc | UnaryOp::Dec,
            ..
        } | InstructionKind::Binary {
            op: BinaryOp::Add | BinaryOp::Sub,
            ..
        }
    )
}

/// Whether `instruction` is additive arithmetic with a tagged fixnum result
/// and fixnum-represented operands, so that it cannot overflow.
fn is_exact(function: &Function, instruction: &Instruction) -> bool {
    let fixnum = |representation: Option<Representation>| {
        matches!(
            representation,
            Some(Representation::FixnumTagged | Representation::FixnumUnboxed)
        )
    };
    is_additive(&instruction.kind)
        && instruction.representation == Some(Representation::FixnumTagged)
        && instruction
            .kind
            .operands()
            .iter()
            .all(|operand| fixnum(function.representations.get(operand).copied()))
}

/// Removes the effects of the additive arithmetic that [`is_exact`] proves
/// free of overflow; returns how many.
///
/// GC: such an instruction has no slow path once emitted, so it must not be a
/// safepoint for the root planner, which runs afterwards.
fn make_exact(function: &mut Function) -> usize {
    let exact: Vec<(usize, usize)> = function
        .blocks
        .iter()
        .enumerate()
        .flat_map(|(b, block)| {
            block
                .instructions
                .iter()
                .enumerate()
                .filter(|(_, instruction)| instruction.effects.may_safepoint())
                .filter(|(_, instruction)| is_exact(function, instruction))
                .map(move |(i, _)| (b, i))
        })
        .collect();
    for &(block, index) in &exact {
        function.blocks[block].instructions[index].effects = Effects::none();
    }
    exact.len()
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
            verify_vector_reads(function, block, &facts)?;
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
    if let Some(instruction) = block.instructions.iter().find(|instruction| {
        is_additive(&instruction.kind)
            && !instruction.effects.may_safepoint()
            && !is_exact(function, instruction)
    }) {
        return Err(VerifyError::new(format!(
            "{}: {:?} sem overflow sem fato que o justifique",
            function.name, instruction.result
        )));
    }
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

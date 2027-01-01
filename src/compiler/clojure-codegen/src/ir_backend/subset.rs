//! The subset that the IR backend compiles (#505), and the owner of every
//! construct outside it.
//!
//! The check runs on a verified function before any emission and returns it
//! rewritten with its fresh tuples and records replaced by their values
//! (#1176), with its short-circuit joins threaded (#1529), with its unboxed
//! doubles (#1488), with its loops versioned on a type test of the
//! invariants they unbox or count (#1529, #514), with its regions (#513) and counted loops
//! (#1164) versioned on a fixnum test, with the products of their counters
//! strength-reduced (#1528), with its SCCP facts (#1163), and with
//! its root plan ([`roots::plan`]), so the emitter may rely on it: every
//! instruction and terminator it meets is in the subset, every runtime call
//! names an ABI function with its argument count and minimum effects, and
//! every heap value live across a safepoint has a proven root slot.

use super::roots;
use crate::runtime_abi::AbiRuntimeTable;
use clojure_ir::{
    verify_runtime_calls, BinaryOp, Function, FunctionId, HeapConstant, Instruction,
    InstructionKind, Representation, Terminator, UnaryOp, VerifyOptions,
};
use std::collections::BTreeMap;

/// `function` with its root plan when it is in the subset; otherwise the
/// reason, in the diagnostic's words.
pub(super) fn check(
    function: &Function,
    pool: &[HeapConstant],
    factories: &BTreeMap<FunctionId, Vec<String>>,
) -> Result<Function, String> {
    if !function.regions.is_empty() {
        return Err(unsupported("região de exceção", 1384));
    }
    for block in &function.blocks {
        for instruction in &block.instructions {
            check_instruction(instruction)?;
        }
        check_terminator(&block.terminator)?;
    }
    verify_runtime_calls(function, AbiRuntimeTable::shared()).map_err(|error| error.to_string())?;
    let mut function = function.clone();
    clojure_ir::replace_scalars(&mut function, pool, factories);
    clojure_ir::forward_invariant_parameters(&mut function);
    clojure_ir::thread_jumps(&mut function);
    clojure_ir::unbox_doubles(&mut function, pool);
    clojure_ir::version_invariant_reads(&mut function);
    clojure_ir::version_fixnum_regions(&mut function);
    clojure_ir::version_counted_loops(&mut function);
    clojure_ir::reduce_derived_indices(&mut function);
    apply_facts(&mut function)?;
    roots::plan(&function)
}

/// Rewrites `function` with its SCCP facts (#1163) before its roots are
/// planned, then checks the result and every narrowed representation.
///
/// # Errors
///
/// The verifier's message when the rewritten function is invalid or a fixnum
/// representation lacks a fact.
fn apply_facts(function: &mut Function) -> Result<(), String> {
    clojure_ir::propagate_facts(function);
    clojure_ir::verify_function(function, VerifyOptions::default())
        .and_then(|()| clojure_ir::verify_facts(function))
        .map_err(|error| format!("IR inválida após os fatos: {error}"))
}

/// The diagnostic of `construct`, owned by issue `owner`.
pub(super) fn unsupported(construct: &str, owner: u32) -> String {
    format!("{construct} ainda não tem backend IR (#{owner})")
}

/// `Ok` for an instruction of the subset.
fn check_instruction(instruction: &Instruction) -> Result<(), String> {
    let owner = match &instruction.kind {
        InstructionKind::Constant(_)
        | InstructionKind::Copy(_)
        | InstructionKind::TypeTest { .. }
        | InstructionKind::RootStore { .. }
        | InstructionKind::SlowPathRootStore { .. }
        | InstructionKind::RootClear { .. }
        | InstructionKind::SlowPathRootClear { .. }
        | InstructionKind::ArgvClear { .. }
        | InstructionKind::Call { .. }
        | InstructionKind::CoreFast { .. }
        | InstructionKind::InlineCall { .. }
        | InstructionKind::VectorOf { .. }
        | InstructionKind::CallValue { .. }
        | InstructionKind::Apply { .. }
        | InstructionKind::FunctionRef(_)
        | InstructionKind::MakeClosure { .. }
        | InstructionKind::Capture { .. }
        | InstructionKind::LoadConstant(_)
        | InstructionKind::GlobalRead(_)
        | InstructionKind::GlobalDefine { .. }
        | InstructionKind::DoubleUnbox { .. }
        | InstructionKind::DoubleBox(_)
        | InstructionKind::DoubleArith { .. }
        | InstructionKind::DoubleCompare { .. } => None,
        InstructionKind::RuntimeCall { .. } => return check_runtime_result(instruction),
        InstructionKind::Unary { op, .. } => return check_result(instruction, *op != UnaryOp::Not),
        InstructionKind::Binary { op, .. } => return check_result(instruction, is_arithmetic(*op)),
        InstructionKind::Guard { .. } => Some(("Guard", 513)),
        InstructionKind::SaveState(_) => Some(("SaveState", 1384)),
        InstructionKind::RestoreState { .. } => Some(("RestoreState", 1384)),
    };
    match owner {
        Some((construct, owner)) => Err(unsupported(construct, owner)),
        None => Ok(()),
    }
}

/// `Ok` unless a checked operation (`checked`) declares an unboxed result,
/// which its slow path cannot produce without a range proof.
fn check_result(instruction: &Instruction, checked: bool) -> Result<(), String> {
    if checked && instruction.representation == Some(Representation::FixnumUnboxed) {
        return Err(
            "resultado unboxed de operação checked exige prova de intervalo (#516)".to_owned(),
        );
    }
    Ok(())
}

/// `Ok` unless a runtime call declares an unboxed or state result: a runtime
/// function returns a tagged value.
fn check_runtime_result(instruction: &Instruction) -> Result<(), String> {
    match instruction.representation {
        Some(Representation::FixnumUnboxed | Representation::State) => {
            Err("resultado não tagged de RuntimeCall".to_owned())
        }
        _ => Ok(()),
    }
}

/// Whether `op` is checked arithmetic, whose slow path may box its result.
fn is_arithmetic(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul)
}

/// `Ok` for a terminator of the subset.
fn check_terminator(terminator: &Terminator) -> Result<(), String> {
    match terminator {
        Terminator::Invoke(_) => Err(unsupported("Invoke", 1384)),
        Terminator::ArityDispatch(_)
        | Terminator::ForwardDispatch(_)
        | Terminator::Branch { .. }
        | Terminator::CondBranch { .. }
        | Terminator::Return(_)
        | Terminator::Throw(_)
        | Terminator::Unreachable => Ok(()),
    }
}

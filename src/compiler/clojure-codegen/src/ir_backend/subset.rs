//! The scalar subset that the IR backend compiles (#505), and the owner of
//! every construct outside it.
//!
//! The check runs on a verified function before any emission and returns it
//! with its root plan ([`roots::plan`]), so the emitter may rely on it: every
//! instruction and terminator it meets is in the subset, and every heap value
//! live across a safepoint has a proven root slot.

use super::roots;
use clojure_ir::{
    BinaryOp, Function, FunctionAbi, Instruction, InstructionKind, Representation, Terminator,
    UnaryOp,
};

/// `function` with its root plan when it is in the subset; otherwise the
/// reason, in the diagnostic's words.
pub(super) fn check(function: &Function) -> Result<Function, String> {
    if function.abi != FunctionAbi::Tagged {
        return Err(unsupported("entrada privada", 1446));
    }
    if !function.regions.is_empty() {
        return Err(unsupported("região de exceção", 1384));
    }
    for block in &function.blocks {
        for instruction in &block.instructions {
            check_instruction(instruction)?;
        }
        check_terminator(&block.terminator)?;
    }
    roots::plan(function)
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
        | InstructionKind::RootStore { .. } => None,
        InstructionKind::Unary { op, .. } => return check_result(instruction, *op != UnaryOp::Not),
        InstructionKind::Binary { op, .. } => return check_result(instruction, is_arithmetic(*op)),
        InstructionKind::Guard { .. } => Some(("Guard", 513)),
        InstructionKind::RuntimeCall { .. } => Some(("RuntimeCall", 1445)),
        InstructionKind::LoadConstant(_) => Some(("LoadConstant", 1445)),
        InstructionKind::GlobalRead(_) => Some(("GlobalRead", 1445)),
        InstructionKind::GlobalDefine { .. } => Some(("GlobalDefine", 1445)),
        InstructionKind::Capture { .. } => Some(("Capture", 1444)),
        InstructionKind::FunctionRef(_) => Some(("FunctionRef", 1444)),
        InstructionKind::MakeClosure { .. } => Some(("MakeClosure", 1444)),
        InstructionKind::Call { .. } => Some(("Call", 1444)),
        InstructionKind::CallValue { .. } => Some(("CallValue", 1444)),
        InstructionKind::Apply { .. } => Some(("Apply", 1444)),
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

/// Whether `op` is checked arithmetic, whose slow path may box its result.
fn is_arithmetic(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul)
}

/// `Ok` for a terminator of the subset.
fn check_terminator(terminator: &Terminator) -> Result<(), String> {
    match terminator {
        Terminator::ArityDispatch(methods) if methods.iter().any(|m| m.arity.variadic) => {
            Err(unsupported("método variádico", 1446))
        }
        Terminator::ForwardDispatch(_) => Err(unsupported("ForwardDispatch", 1446)),
        Terminator::Invoke(_) => Err(unsupported("Invoke", 1384)),
        Terminator::ArityDispatch(_)
        | Terminator::Branch { .. }
        | Terminator::CondBranch { .. }
        | Terminator::Return(_)
        | Terminator::Throw(_)
        | Terminator::Unreachable => Ok(()),
    }
}

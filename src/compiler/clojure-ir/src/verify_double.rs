//! Verification of unboxed doubles (#1488).
//!
//! A value of [`Representation::DoubleUnboxed`] is a raw IEEE-754 double: no
//! tagged operation may read it, no ABI boundary may carry it, and no root
//! slot may hold it. Only the operations of [`crate::double_op`] and `Copy`
//! read one; the others only produce one from their declared operands.

use crate::verify::VerifyError;
use crate::{Constant, Function, Instruction, InstructionKind, Representation, ValueId};

/// Checks the double rules of `instruction` in `function`:
/// - `DoubleUnbox` reads a tagged value and yields a double;
/// - `DoubleBox` reads a double and yields a heap reference;
/// - `DoubleArith` reads two doubles and yields a double;
/// - `DoubleCompare` reads two doubles and yields an immediate boolean;
/// - `Copy` keeps the representation of a double;
/// - a double constant yields a double;
/// - no other instruction reads or yields a double.
///
/// # Errors
///
/// A [`VerifyError`] that names the first violated rule.
pub(crate) fn verify_double_instruction(
    function: &Function,
    instruction: &Instruction,
) -> Result<(), VerifyError> {
    use InstructionKind as K;
    let result = instruction.representation;
    let (operands, expected): (Vec<(ValueId, bool)>, Option<Representation>) =
        match &instruction.kind {
            K::DoubleUnbox { value, .. } => {
                crate::verify::require_tagged(function, *value)?;
                (Vec::new(), Some(Representation::DoubleUnboxed))
            }
            K::DoubleBox(value) => (vec![(*value, true)], Some(Representation::HeapReference)),
            K::DoubleArith { left, right, .. } => (
                vec![(*left, true), (*right, true)],
                Some(Representation::DoubleUnboxed),
            ),
            K::DoubleCompare { left, right, .. } => (
                vec![(*left, true), (*right, true)],
                Some(Representation::BooleanImmediate),
            ),
            K::Copy(value) => return verify_copy(function, *value, result),
            K::Constant(Constant::Double(_)) => (Vec::new(), Some(Representation::DoubleUnboxed)),
            other => {
                let operands = other.operands().into_iter().map(|value| (value, false));
                (operands.collect(), None)
            }
        };
    for (value, double) in operands {
        require_double(function, value, double)?;
    }
    match expected {
        Some(expected) if result != Some(expected) => Err(VerifyError::new(format!(
            "operação de double precisa de resultado {expected:?}"
        ))),
        None if result == Some(Representation::DoubleUnboxed) => Err(VerifyError::new(
            "resultado DoubleUnboxed fora de operação de double",
        )),
        _ => Ok(()),
    }
}

/// Error when `value`, the condition of a branch or the result of a private
/// entry, is an unboxed double: its truth is not a tagged value's, and a
/// private entry returns a word.
pub(crate) fn reject_double(function: &Function, value: ValueId) -> Result<(), VerifyError> {
    require_double(function, value, false)
}

/// Error unless a `Copy` of `value` keeps its double representation in
/// `result`, in both directions.
fn verify_copy(
    function: &Function,
    value: ValueId,
    result: Option<Representation>,
) -> Result<(), VerifyError> {
    let source = is_double(function, value);
    if source != (result == Some(Representation::DoubleUnboxed)) {
        return Err(VerifyError::new(format!(
            "cópia de v{} muda a representação DoubleUnboxed",
            value.0
        )));
    }
    Ok(())
}

/// Error unless `value` is an unboxed double exactly when `double` holds.
fn require_double(function: &Function, value: ValueId, double: bool) -> Result<(), VerifyError> {
    match (is_double(function, value), double) {
        (true, false) => Err(VerifyError::new(format!(
            "v{} é DoubleUnboxed num operando tagged",
            value.0
        ))),
        (false, true) => Err(VerifyError::new(format!(
            "v{} precisa ser DoubleUnboxed",
            value.0
        ))),
        _ => Ok(()),
    }
}

/// Whether `value` has the unboxed double representation.
fn is_double(function: &Function, value: ValueId) -> bool {
    function.representations.get(&value) == Some(&Representation::DoubleUnboxed)
}

#[cfg(test)]
#[path = "../tests/unit/verify_double/mod.rs"]
mod tests;

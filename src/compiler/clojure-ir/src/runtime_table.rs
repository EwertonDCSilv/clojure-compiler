//! Runtime-call effect contract (D39 of #497). The backend injects a
//! [`RuntimeTable`] built from its runtime ABI, so this crate stays independent
//! of the C runtime: [`verify_runtime_calls`] rejects an unknown symbol, a
//! wrong argument count, and an effect set below the runtime's minimum, such as
//! an allocating function declared pure.

use crate::{Effects, Function, InstructionKind, Terminator, VerifyError};

/// What the runtime ABI declares about one imported function.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuntimeDescriptor {
    /// Number of C parameters.
    pub arity: usize,
    /// Effects every call of the function must declare.
    pub minimum: Effects,
}

/// Source of [`RuntimeDescriptor`]s, by runtime symbol.
pub trait RuntimeTable {
    /// The descriptor of `symbol`, or `None` when the runtime does not export it.
    fn descriptor(&self, symbol: &str) -> Option<RuntimeDescriptor>;
}

/// Checks every runtime call of `function`, including one wrapped by an
/// invoke, against `table`.
///
/// # Errors
///
/// The first call with an unknown symbol, a wrong argument count, or effects
/// missing one of the descriptor's minimum flags, as a Portuguese diagnostic.
pub fn verify_runtime_calls(
    function: &Function,
    table: &dyn RuntimeTable,
) -> Result<(), VerifyError> {
    for block in &function.blocks {
        for instruction in &block.instructions {
            verify_call(&instruction.kind, instruction.effects, table)?;
        }
        if let Terminator::Invoke(invoke) = &block.terminator {
            verify_call(&invoke.call, invoke.effects, table)?;
        }
    }
    Ok(())
}

/// Checks `kind` against its descriptor when it is a runtime call.
fn verify_call(
    kind: &InstructionKind,
    effects: Effects,
    table: &dyn RuntimeTable,
) -> Result<(), VerifyError> {
    let (symbol, arguments) = match kind {
        InstructionKind::RuntimeCall { symbol, arguments } => (symbol.as_str(), arguments),
        // The slow path of an inline primitive is its runtime call (#1456).
        InstructionKind::InlineCall { op, arguments } => (op.slow_symbol(), arguments),
        _ => return Ok(()),
    };
    let Some(descriptor) = table.descriptor(symbol) else {
        return Err(VerifyError::new(format!(
            "símbolo de runtime desconhecido: {symbol}"
        )));
    };
    if arguments.len() != descriptor.arity {
        return Err(VerifyError::new(format!(
            "{symbol} recebe {} argumentos, a ABI declara {}",
            arguments.len(),
            descriptor.arity
        )));
    }
    if !effects.contains(descriptor.minimum) {
        return Err(VerifyError::new(format!(
            "{symbol} declara efeitos 0x{:02x} sem os mínimos 0x{:02x}",
            effects.bits(),
            descriptor.minimum.bits()
        )));
    }
    Ok(())
}

//! Whole-module verification: the constant pool, unique function names, the
//! program entry, and every cross-function, constant, and global reference, on
//! top of [`verify_function`] for each function.

use crate::verify::require_tagged;
use crate::{
    verify_function, CoreFastOp, Function, FunctionAbi, FunctionId, InstructionKind, Module,
    Representation, ValueId, VerifyError, VerifyOptions,
};
use std::collections::BTreeSet;

/// Verifies `module`: its pool, names, and entry, then each function and the
/// references it makes. A function's error is prefixed by its name.
///
/// # Errors
///
/// Returns the first violation found, as a Portuguese diagnostic.
pub fn verify_module(module: &Module, options: VerifyOptions) -> Result<(), VerifyError> {
    verify_pool(module)?;
    verify_names(module)?;
    verify_main(module)?;
    for (index, function) in module.functions.iter().enumerate() {
        let prefixed = |error: VerifyError| VerifyError::new(format!("{}: {error}", function.name));
        verify_function(function, options).map_err(prefixed)?;
        verify_abi(module, FunctionId(index as u32), function).map_err(prefixed)?;
        verify_argv_callees(module, function).map_err(prefixed)?;
        verify_private_callees(module, function).map_err(prefixed)?;
        verify_references(module, function).map_err(prefixed)?;
    }
    Ok(())
}

/// Checks that a constant collection references only earlier pool entries, so
/// the pool is acyclic and can be built in order.
fn verify_pool(module: &Module) -> Result<(), VerifyError> {
    for (index, constant) in module.constants.iter().enumerate() {
        if let Some(late) = constant
            .references()
            .into_iter()
            .find(|id| id.0 as usize >= index)
        {
            return Err(VerifyError::new(format!(
                "constante c{index} referencia c{}, que não a precede",
                late.0
            )));
        }
    }
    Ok(())
}

/// Checks that no two functions share a linkage name.
fn verify_names(module: &Module) -> Result<(), VerifyError> {
    let mut names = BTreeSet::new();
    for function in &module.functions {
        if !names.insert(function.name.as_str()) {
            return Err(VerifyError::new(format!(
                "função {} definida mais de uma vez",
                function.name
            )));
        }
    }
    Ok(())
}

/// Checks that the program entry is a tagged function without parameters or
/// captures.
fn verify_main(module: &Module) -> Result<(), VerifyError> {
    let Some(id) = module.main else {
        return Ok(());
    };
    let main = callee(module, id).map_err(|error| VerifyError::new(format!("main: {error}")))?;
    let entry_parameters = main
        .block(main.entry)
        .map_or(0, |block| block.parameters.len());
    if main.abi != FunctionAbi::Tagged || entry_parameters != 0 || main.captures != 0 {
        return Err(VerifyError::new(format!(
            "main f{} precisa ser tagged, sem parâmetros e sem capturas",
            id.0
        )));
    }
    Ok(())
}

/// Checks that a private entry specializes another function, which is tagged.
fn verify_abi(module: &Module, id: FunctionId, function: &Function) -> Result<(), VerifyError> {
    let FunctionAbi::Private { of } = function.abi else {
        return Ok(());
    };
    let specialized = callee(module, of)?;
    if of == id || specialized.abi != FunctionAbi::Tagged {
        return Err(VerifyError::new(format!(
            "entrada privada de f{}, que não é uma função tagged",
            of.0
        )));
    }
    Ok(())
}

/// Checks that every callee in [`Function::argv_callees`] has the generic
/// tagged entry (#1464): an argument of a call to a private entry, which no
/// `argv` roots, must keep its root slot.
fn verify_argv_callees(module: &Module, function: &Function) -> Result<(), VerifyError> {
    for &id in &function.argv_callees {
        if callee(module, id)?.abi != FunctionAbi::Tagged {
            return Err(VerifyError::new(format!(
                "f{} em argv_callees não tem entrada tagged",
                id.0
            )));
        }
    }
    Ok(())
}

/// Checks that every callee in [`Function::private_callees`] has a private
/// entry (#512): an argument of a call of a generic entry that dies at the
/// call is rooted by `argv` only while [`Function::argv_callees`] lists it.
fn verify_private_callees(module: &Module, function: &Function) -> Result<(), VerifyError> {
    for &id in &function.private_callees {
        if callee(module, id)?.abi == FunctionAbi::Tagged {
            return Err(VerifyError::new(format!(
                "f{} em private_callees não tem entrada privada",
                id.0
            )));
        }
    }
    Ok(())
}

/// Checks every constant, global, and function referenced by `function`.
fn verify_references(module: &Module, function: &Function) -> Result<(), VerifyError> {
    let instructions = function.blocks.iter().flat_map(|block| &block.instructions);
    for instruction in instructions {
        match &instruction.kind {
            InstructionKind::LoadConstant(id) if module.constant(*id).is_none() => {
                return Err(VerifyError::new(format!("constante c{} inexistente", id.0)));
            }
            InstructionKind::GlobalRead(global) | InstructionKind::GlobalDefine { global, .. }
                if global.0 >= module.global_count =>
            {
                return Err(VerifyError::new(format!(
                    "global g{} fora da tabela de {} globais",
                    global.0, module.global_count
                )));
            }
            InstructionKind::FunctionRef(id) => verify_function_value(module, *id, None)?,
            InstructionKind::MakeClosure {
                function: id,
                captures,
            } => verify_function_value(module, *id, Some(captures.len()))?,
            InstructionKind::Call { callee, arguments } => {
                verify_call(module, function, *callee, arguments)?;
            }
            InstructionKind::CoreFast {
                op,
                callee,
                arguments,
            } => verify_core_fast(module, function, *op, *callee, arguments)?,
            _ => {}
        }
    }
    Ok(())
}

/// Checks that `id` names a tagged function that can be a value: without
/// captures for a function reference (`captures` is `None`), or with exactly
/// `captures` for a closure.
fn verify_function_value(
    module: &Module,
    id: FunctionId,
    captures: Option<usize>,
) -> Result<(), VerifyError> {
    let target = callee(module, id)?;
    if target.abi != FunctionAbi::Tagged {
        return Err(VerifyError::new(format!(
            "f{} é uma entrada privada e não é um valor de função",
            id.0
        )));
    }
    match captures {
        None if target.captures != 0 => Err(VerifyError::new(format!(
            "fn.ref de f{}, que tem capturas, exige closure",
            id.0
        ))),
        Some(count) if count != target.captures as usize => Err(VerifyError::new(format!(
            "closure de f{} recebe {count} capturas, a função declara {}",
            id.0, target.captures
        ))),
        _ => Ok(()),
    }
}

/// Checks that a `CoreFast` of `op` calls, on its slow path, the tagged
/// compiled-core function whose linkage name and arity are those of `op`
/// (#1455), with tagged arguments.
fn verify_core_fast(
    module: &Module,
    caller: &Function,
    op: CoreFastOp,
    id: FunctionId,
    arguments: &[ValueId],
) -> Result<(), VerifyError> {
    let target = callee(module, id)?;
    if target.abi != FunctionAbi::Tagged
        || CoreFastOp::of(&target.name, arguments.len()) != Some(op)
    {
        return Err(VerifyError::new(format!(
            "core.fast {} com {} argumentos não corresponde a f{} ({})",
            op.core_name(),
            arguments.len(),
            id.0,
            target.name
        )));
    }
    arguments
        .iter()
        .try_for_each(|value| require_tagged(caller, *value))
}

/// Checks a direct call: tagged arguments for a generic entry, whose arity is
/// checked at run time; exactly the parameters of a private entry otherwise.
fn verify_call(
    module: &Module,
    caller: &Function,
    id: FunctionId,
    arguments: &[ValueId],
) -> Result<(), VerifyError> {
    let target = callee(module, id)?;
    if target.abi == FunctionAbi::Tagged {
        return arguments
            .iter()
            .try_for_each(|value| require_tagged(caller, *value));
    }
    let parameters = target
        .block(target.entry)
        .map_or(&[][..], |block| &block.parameters);
    if parameters.len() != arguments.len() {
        return Err(VerifyError::new(format!(
            "chamada de f{} passa {} argumentos para {} parâmetros",
            id.0,
            arguments.len(),
            parameters.len()
        )));
    }
    for (argument, parameter) in arguments.iter().zip(parameters) {
        // INVARIANT: `verify_function` accepted the caller, so every operand has a
        // definition and the representation table has exactly those values.
        let actual = caller.representations[argument];
        let compatible = actual == parameter.representation
            || (parameter.representation == Representation::UnknownTagged
                && !matches!(
                    actual,
                    Representation::FixnumUnboxed | Representation::DoubleUnboxed
                ));
        if !compatible {
            return Err(VerifyError::new(format!(
                "chamada de f{} mistura {actual:?} com {:?}",
                id.0, parameter.representation
            )));
        }
    }
    Ok(())
}

/// The function `id`, or an error naming it.
fn callee(module: &Module, id: FunctionId) -> Result<&Function, VerifyError> {
    module
        .function(id)
        .ok_or_else(|| VerifyError::new(format!("função f{} inexistente", id.0)))
}

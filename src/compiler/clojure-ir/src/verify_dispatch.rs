//! Verification of the dispatch terminators of a generic entry: where they may
//! appear, the `self` parameter, and the Clojure rules for method arities.

use crate::{
    Arity, Block, BlockId, Function, FunctionAbi, MethodEntry, Representation, Terminator,
    VerifyError,
};
use std::collections::{BTreeMap, BTreeSet};

/// Checks a dispatch terminator of `block`: it ends the entry block of a tagged
/// function whose only entry parameter is the callable `self`, and an
/// [`Terminator::ArityDispatch`] follows [`verify_arities`] and
/// [`verify_method_blocks`].
pub(crate) fn verify_dispatch(
    function: &Function,
    block: &Block,
    blocks: &BTreeMap<BlockId, &Block>,
) -> Result<(), VerifyError> {
    if block.id != function.entry {
        return Err(VerifyError::new(format!(
            "dispatch fora do bloco de entrada (b{})",
            block.id.0
        )));
    }
    if function.abi != FunctionAbi::Tagged {
        return Err(VerifyError::new("dispatch em entrada privada"));
    }
    let self_only = matches!(
        block.parameters.as_slice(),
        [parameter] if parameter.representation == Representation::CallableTagged
    );
    if !self_only {
        return Err(VerifyError::new(
            "entrada com dispatch exige o parâmetro self callable",
        ));
    }
    match &block.terminator {
        Terminator::ArityDispatch(methods) => {
            verify_arities(methods)?;
            verify_method_blocks(function.entry, methods, blocks)
        }
        _ => Ok(()),
    }
}

/// Checks the arity rules of the JVM compiler: at least one method, distinct
/// fixed arities, at most one variadic method, and no fixed arity with more
/// parameters than the variadic one's positional parameters.
fn verify_arities(methods: &[MethodEntry]) -> Result<(), VerifyError> {
    if methods.is_empty() {
        return Err(VerifyError::new("dispatch de aridade sem métodos"));
    }
    let mut fixed = BTreeSet::new();
    let mut variadic = None;
    for method in methods {
        if method.arity.variadic {
            if variadic.replace(method.arity.fixed).is_some() {
                return Err(VerifyError::new("mais de um método variádico"));
            }
        } else if !fixed.insert(method.arity.fixed) {
            return Err(VerifyError::new(format!(
                "aridade {} declarada mais de uma vez",
                method.arity.fixed
            )));
        }
    }
    match (variadic, fixed.last()) {
        (Some(rest), Some(&largest)) if largest > rest => Err(VerifyError::new(format!(
            "aridade fixa {largest} maior que a variádica {rest}+"
        ))),
        _ => Ok(()),
    }
}

/// Checks that each method enters a block other than the function entry whose
/// parameters, all tagged, receive exactly the arguments its arity binds.
fn verify_method_blocks(
    entry: BlockId,
    methods: &[MethodEntry],
    blocks: &BTreeMap<BlockId, &Block>,
) -> Result<(), VerifyError> {
    for method in methods {
        if method.target == entry {
            return Err(VerifyError::new("método entra no bloco de entrada"));
        }
        let Some(block) = blocks.get(&method.target) else {
            return Err(VerifyError::new(format!(
                "método em bloco inexistente b{}",
                method.target.0
            )));
        };
        if block.parameters.len() != method.arity.parameter_count() {
            return Err(VerifyError::new(format!(
                "método de aridade {} em b{} recebe {} parâmetros",
                arity_name(method.arity),
                method.target.0,
                block.parameters.len()
            )));
        }
        if block
            .parameters
            .iter()
            .any(|parameter| parameter.representation != Representation::UnknownTagged)
        {
            return Err(VerifyError::new(format!(
                "parâmetro de método em b{} precisa ser tagged",
                method.target.0
            )));
        }
    }
    Ok(())
}

/// `N` for a fixed arity, `N+` for a variadic one, as the printer writes it.
pub(crate) fn arity_name(arity: Arity) -> String {
    if arity.variadic {
        format!("{}+", arity.fixed)
    } else {
        arity.fixed.to_string()
    }
}

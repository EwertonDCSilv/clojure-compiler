//! Private fixed-arity entries of directly called functions (#512, ADR-0015).
//!
//! A direct `Call` of a tagged function passes its arguments through the
//! generic entry: the caller pushes them on the shadow stack as `argv`, and
//! the callee checks `argc` against its methods and loads each argument back.
//! [`add_private_entries`] gives each eligible function a copy of its body
//! behind a [`FunctionAbi::Private`] entry, whose parameters are the method
//! parameters in registers, and makes every direct call of the method's
//! arity call that copy. The tagged function keeps its generic entry for
//! every use as a value: a function reference, a closure, a compiled-core
//! slow path, or a call through a function object.
//!
//! A function is eligible when it is tagged, is not the program entry, has no
//! captures and no `try` region, is not a record factory, and its entry block
//! only dispatches to one fixed-arity method without reading `self`. The
//! copy's entry branches to the method block, so the method body and every
//! `recur` back to it are those of the tagged function.
//!
//! GC: a private entry's arguments arrive in registers, so nothing roots them
//! for the callee, which root planning handles by giving each one live at a
//! safepoint a slot ([`crate::plan_roots`]) and stores it there before that
//! safepoint. The caller lists the callee in [`Function::private_callees`],
//! so it roots only an argument it still needs after the call; one that dies
//! there, such as the head of a lazy sequence, is not kept alive for the
//! whole call.

use crate::ssa_copy::BlockCopier;
use crate::{
    Block, BlockParam, Function, FunctionAbi, FunctionId, InstructionKind, Module, Terminator,
    ValueId,
};
use std::collections::BTreeMap;

/// The linkage-name suffix of a private entry, a character no Clojure
/// symbol's mangled name contains.
const PRIVATE_SUFFIX: &str = ".private";

/// The method of an eligible function: its fixed arity and the entry branch
/// target that receives the arguments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Method {
    /// The fixed parameter count.
    pub(crate) fixed: usize,
    /// The method block, whose parameters receive the arguments.
    pub(crate) target: crate::BlockId,
}

/// Adds a private entry for each eligible function of `module` that some
/// direct call reaches with its fixed arity, and redirects those calls to it.
/// Each private entry is appended after the existing functions, so no
/// [`FunctionId`] changes. Returns the private entry of each specialized
/// function.
pub fn add_private_entries(module: &mut Module) -> BTreeMap<FunctionId, FunctionId> {
    let methods = eligible_methods(module);
    let mut privates = BTreeMap::new();
    for (id, method) in &methods {
        let private = FunctionId(module.functions.len() as u32);
        let copy = private_copy(&module.functions[id.0 as usize], *id, *method);
        module.functions.push(copy);
        privates.insert(*id, (private, method.fixed));
    }
    for function in &mut module.functions {
        redirect_calls(function, &privates);
    }
    privates
        .into_iter()
        .map(|(id, (private, _))| (id, private))
        .collect()
}

/// The method of every eligible function that a direct call of its arity
/// reaches.
fn eligible_methods(module: &Module) -> BTreeMap<FunctionId, Method> {
    let factories = crate::record_factories(module);
    let called = direct_calls(module);
    (0u32..)
        .zip(&module.functions)
        .map(|(index, function)| (FunctionId(index), function))
        .filter(|(id, _)| module.main != Some(*id) && !factories.contains_key(id))
        .filter_map(|(id, function)| single_method(function).map(|method| (id, method)))
        .filter(|(id, method)| {
            called
                .get(id)
                .is_some_and(|arities| arities.contains(&method.fixed))
        })
        .collect()
}

/// The argument counts of the direct calls of each function of `module`.
fn direct_calls(module: &Module) -> BTreeMap<FunctionId, Vec<usize>> {
    let mut called: BTreeMap<FunctionId, Vec<usize>> = BTreeMap::new();
    let instructions = module
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions);
    for instruction in instructions {
        if let InstructionKind::Call { callee, arguments } = &instruction.kind {
            called.entry(*callee).or_default().push(arguments.len());
        }
    }
    called
}

/// The only method of `function` when the function may get a private entry:
/// tagged, without captures or `try` regions, and with an entry block that
/// only dispatches to one fixed-arity method and whose `self` nothing reads.
pub(crate) fn single_method(function: &Function) -> Option<Method> {
    if function.abi != FunctionAbi::Tagged || function.captures != 0 {
        return None;
    }
    if !function.regions.is_empty() {
        return None;
    }
    let entry = function.block(function.entry)?;
    let Terminator::ArityDispatch(methods) = &entry.terminator else {
        return None;
    };
    let [method] = methods.as_slice() else {
        return None;
    };
    if method.arity.variadic || !entry.instructions.is_empty() {
        return None;
    }
    let reads_self = entry
        .parameters
        .iter()
        .any(|parameter| is_used(function, parameter.value));
    (!reads_self).then_some(Method {
        fixed: method.arity.fixed as usize,
        target: method.target,
    })
}

/// Whether an instruction or terminator of `function` reads `value`.
fn is_used(function: &Function, value: ValueId) -> bool {
    function.blocks.iter().any(|block| {
        block
            .instructions
            .iter()
            .any(|instruction| instruction.kind.operands().contains(&value))
            || block.terminator.operands().contains(&value)
    })
}

/// The private entry of `function`, the tagged function `of`: a copy whose
/// entry block, in place of the arity dispatch, receives the arguments of
/// `method` and branches to its block.
fn private_copy(function: &Function, of: FunctionId, method: Method) -> Function {
    let mut copy = function.clone();
    copy.name = format!("{}{PRIVATE_SUFFIX}", function.name);
    copy.abi = FunctionAbi::Private { of };
    let mut copier = BlockCopier::new(&copy);
    let entry = copier.fresh_block();
    let parameters = method_parameters(&mut copier, &mut copy, method);
    let arguments = parameters.iter().map(|parameter| parameter.value).collect();
    let dispatch = copy.entry;
    if let Some(old) = copy.block(dispatch) {
        for parameter in old.parameters.clone() {
            copy.representations.remove(&parameter.value);
        }
    }
    copy.blocks.retain(|block| block.id != dispatch);
    copy.blocks.insert(
        0,
        Block {
            id: entry,
            parameters,
            instructions: Vec::new(),
            terminator: Terminator::Branch {
                target: method.target,
                arguments,
            },
            region: None,
        },
    );
    copy.entry = entry;
    copy
}

/// Fresh entry parameters of `copy` with the representations of the first
/// `method.fixed` parameters of the method block.
fn method_parameters(
    copier: &mut BlockCopier,
    copy: &mut Function,
    method: Method,
) -> Vec<BlockParam> {
    let originals: Vec<BlockParam> = copy
        .block(method.target)
        .map(|block| {
            block
                .parameters
                .iter()
                .take(method.fixed)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    originals
        .into_iter()
        .map(|parameter| BlockParam {
            value: copier.fresh_value(copy, parameter.value),
            representation: parameter.representation,
        })
        .collect()
}

/// Makes every direct call in `function` of a specialized function, with the
/// fixed arity of its private entry, call that entry.
fn redirect_calls(function: &mut Function, privates: &BTreeMap<FunctionId, (FunctionId, usize)>) {
    let instructions = function
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.instructions);
    for instruction in instructions {
        let InstructionKind::Call { callee, arguments } = &mut instruction.kind else {
            continue;
        };
        if let Some((private, fixed)) = privates.get(callee) {
            if arguments.len() == *fixed {
                *callee = *private;
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/private_entries/mod.rs"]
mod tests;

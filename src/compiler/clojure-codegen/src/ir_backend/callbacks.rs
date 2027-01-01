//! Capture-free `fn` literals that the IR backend builds once (#1470).
//!
//! The direct path keeps a capture-free `fn` literal passed straight to a
//! compiled-core function that only calls it, such as `reduce`, in the
//! constant cache (#480, [`crate::constants::hides_function_argument`]):
//! nothing can observe that two evaluations share one object. The integral
//! pipeline lowered the same literal to a `MakeClosure`, which built a new
//! `Fn` at each evaluation. [`hidden_callbacks`] finds those literals in an IR
//! function so the emitter loads the cached value instead.

use crate::constants::hides_function_argument;
use clojure_ir::{Function, FunctionAbi, FunctionId, InstructionKind, Module, ValueId};
use std::collections::{HashMap, HashSet};

/// The results of the capture-free `MakeClosure`s of `function` whose only
/// use, root stores aside, is an argument of a direct `Call` to a function of
/// `module` that hides its function argument.
///
/// A root store of such a value keeps the cached constant, which the cache
/// roots anyway, so it does not count as a use.
pub(super) fn hidden_callbacks(module: &Module, function: &Function) -> HashSet<ValueId> {
    let candidates: HashSet<ValueId> = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| {
            matches!(&instruction.kind, InstructionKind::MakeClosure { captures, .. } if captures.is_empty())
        })
        .filter_map(|instruction| instruction.result)
        .collect();
    if candidates.is_empty() {
        return candidates;
    }
    let (hidden, other) = uses(module, function, &candidates);
    candidates
        .into_iter()
        .filter(|value| hidden.get(value) == Some(&1) && !other.contains(value))
        .collect()
}

/// For the `candidates`, the number of their uses as an argument of a call
/// that hides it, and the set of those with any other use but a root store.
fn uses(
    module: &Module,
    function: &Function,
    candidates: &HashSet<ValueId>,
) -> (HashMap<ValueId, usize>, HashSet<ValueId>) {
    let mut hidden = HashMap::new();
    let mut other = HashSet::new();
    for block in &function.blocks {
        for instruction in &block.instructions {
            let hiding = hiding_arguments(module, &instruction.kind);
            for operand in instruction.kind.operands() {
                if !candidates.contains(&operand) || is_root_store(&instruction.kind) {
                    continue;
                }
                if hiding.contains(&operand) {
                    *hidden.entry(operand).or_insert(0) += 1;
                } else {
                    other.insert(operand);
                }
            }
        }
        other.extend(
            block
                .terminator
                .operands()
                .into_iter()
                .filter(|operand| candidates.contains(operand)),
        );
    }
    (hidden, other)
}

/// The arguments of `kind` when it is a direct call to a function of
/// `module` that hides its function argument; none otherwise. A private
/// entry (#512) hides what the tagged function it specializes hides.
fn hiding_arguments<'k>(module: &Module, kind: &'k InstructionKind) -> &'k [ValueId] {
    match kind {
        InstructionKind::Call { callee, arguments }
            if tagged_name(module, *callee).is_some_and(hides_function_argument) =>
        {
            arguments
        }
        _ => &[],
    }
}

/// The name of function `id` of `module`, or of the tagged function it
/// specializes when it is a private entry.
fn tagged_name(module: &Module, id: FunctionId) -> Option<&str> {
    let function = module.function(id)?;
    match function.abi {
        FunctionAbi::Tagged => Some(function.name.as_str()),
        FunctionAbi::Private { of } => module.function(of).map(|of| of.name.as_str()),
    }
}

/// Whether `kind` only stores a value in a root slot.
fn is_root_store(kind: &InstructionKind) -> bool {
    matches!(
        kind,
        InstructionKind::RootStore { .. } | InstructionKind::SlowPathRootStore { .. }
    )
}

#[cfg(test)]
#[path = "../../tests/unit/ir_backend/callbacks/mod.rs"]
mod tests;

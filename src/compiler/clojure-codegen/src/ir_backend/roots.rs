//! Root safety of the IR backend, which emits no shadow-stack frame (#505).
//!
//! GC: the collector may run at every safepoint, such as the slow path of a
//! checked operation. A heap value live across one must be in a root. The
//! root plan of `clojure-ir` (`plan_roots`) names those values; the backend
//! accepts a function only when each of them is already rooted by the
//! caller, which keeps `argv` in its shadow stack for the whole call. The
//! conservative root frame for every other value belongs to #507.

use clojure_ir::{plan_roots, BlockId, Function, InstructionKind, Terminator, ValueId};
use std::collections::{BTreeMap, BTreeSet};

/// `Ok` when every value the root plan of `function` roots is
/// [`caller_rooted`]; otherwise the reason, naming the first such value.
pub(super) fn check(function: &Function) -> Result<(), String> {
    let mut planned = function.clone();
    plan_roots(&mut planned);
    let rooted = caller_rooted(function);
    match planned
        .root_slots
        .keys()
        .find(|value| !rooted.contains(value))
    {
        Some(value) => Err(format!(
            "v{} precisa de raiz através de um safepoint, o que ainda não tem backend IR (#507)",
            value.0
        )),
        None => Ok(()),
    }
}

/// The values the caller roots for the whole call:
/// - the parameters of the method blocks, read from `argv`;
/// - a `Copy` of such a value;
/// - a block parameter whose every incoming argument is such a value, such
///   as a loop header that `recur` re-enters with method arguments.
///
/// The set is the greatest fixed point of these rules, so a loop header fed
/// only by itself and by method arguments stays in it. O(iterations ×
/// (instructions + edges)); each iteration only removes values.
pub(super) fn caller_rooted(function: &Function) -> BTreeSet<ValueId> {
    let methods = method_parameters(function);
    let incoming = incoming_arguments(function);
    let mut rooted: BTreeSet<ValueId> = function
        .blocks
        .iter()
        .filter(|block| block.id != function.entry)
        .flat_map(|block| block.parameters.iter().map(|parameter| parameter.value))
        .chain(copies(function).into_iter().map(|(result, _)| result))
        .collect();
    loop {
        let next = derive(&methods, &incoming, &copies(function), &rooted);
        if next == rooted {
            return rooted;
        }
        rooted = next;
    }
}

/// One step of [`caller_rooted`]: the values the rules keep, given `rooted`.
fn derive(
    methods: &BTreeSet<ValueId>,
    incoming: &BTreeMap<ValueId, Vec<ValueId>>,
    copies: &[(ValueId, ValueId)],
    rooted: &BTreeSet<ValueId>,
) -> BTreeSet<ValueId> {
    let mut next = methods.clone();
    for (parameter, arguments) in incoming {
        if !methods.contains(parameter) && arguments.iter().all(|a| rooted.contains(a)) {
            next.insert(*parameter);
        }
    }
    next.extend(
        copies
            .iter()
            .filter(|(_, source)| rooted.contains(source))
            .map(|(result, _)| *result),
    );
    next
}

/// The parameters of the blocks that the entry's `ArityDispatch` enters.
fn method_parameters(function: &Function) -> BTreeSet<ValueId> {
    let Some(Terminator::ArityDispatch(methods)) = function
        .blocks
        .iter()
        .find(|block| block.id == function.entry)
        .map(|block| &block.terminator)
    else {
        return BTreeSet::new();
    };
    methods
        .iter()
        .flat_map(|method| parameters(function, method.target))
        .collect()
}

/// The parameter values of block `id`.
fn parameters(function: &Function, id: BlockId) -> Vec<ValueId> {
    function
        .blocks
        .iter()
        .find(|block| block.id == id)
        .map(|block| block.parameters.iter().map(|p| p.value).collect())
        .unwrap_or_default()
}

/// For every parameter of a block other than the entry, the arguments of
/// every edge into its block; the entry's `self` is absent, so it is never
/// caller-rooted.
fn incoming_arguments(function: &Function) -> BTreeMap<ValueId, Vec<ValueId>> {
    let mut incoming: BTreeMap<ValueId, Vec<ValueId>> = BTreeMap::new();
    for block in &function.blocks {
        for (target, arguments) in edges(&block.terminator) {
            for (parameter, argument) in parameters(function, target).into_iter().zip(arguments) {
                incoming.entry(parameter).or_default().push(*argument);
            }
        }
        if block.id != function.entry {
            for parameter in block.parameters.iter().map(|p| p.value) {
                incoming.entry(parameter).or_default();
            }
        }
    }
    incoming
}

/// The `(target, arguments)` of each branch edge of `terminator`.
fn edges(terminator: &Terminator) -> Vec<(BlockId, &[ValueId])> {
    match terminator {
        Terminator::Branch { target, arguments } => vec![(*target, arguments.as_slice())],
        Terminator::CondBranch {
            then_target,
            then_arguments,
            else_target,
            else_arguments,
            ..
        } => vec![
            (*then_target, then_arguments.as_slice()),
            (*else_target, else_arguments.as_slice()),
        ],
        _ => Vec::new(),
    }
}

/// The `(result, source)` of every `Copy` of `function`.
fn copies(function: &Function) -> Vec<(ValueId, ValueId)> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(
            |instruction| match (&instruction.kind, instruction.result) {
                (InstructionKind::Copy(source), Some(result)) => Some((result, *source)),
                _ => None,
            },
        )
        .collect()
}

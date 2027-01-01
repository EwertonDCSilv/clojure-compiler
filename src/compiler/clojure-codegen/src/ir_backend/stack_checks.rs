//! Stack checks of bounded entries in the integral backend (#1167).
//!
//! Every entry opens with the stack check of [`crate::stack_guard`], which a
//! leaf already drops (#1117). After the backend has emitted every function
//! of the module, and before it defines any, this module finds the bounded
//! functions and removes their checks too. A function is strictly bounded
//! when every call it makes is direct and reaches either a quiet runtime
//! function, one that cannot run generated code ([`quiet_runtime`]), or a
//! strictly bounded generated function. A private entry (#512), which no
//! indirect call reaches, is bounded when its direct calls of generated
//! functions reach bounded ones, whatever its other calls run. The chain of
//! generated calls below a bounded function is at most
//! [`MAX_UNCHECKED_DEPTH`] deep.
//!
//! A function in a cycle of direct calls is never bounded, nor a generic
//! entry that calls a value, a protocol, `apply`, a runtime function that
//! may run generated code, such as `cljn_nth` on a `deftype`, or a function
//! that is not strictly bounded. So every unbounded recursion still passes
//! a checked entry in each round and still throws a catchable
//! `StackOverflowError` ([`bounded`] gives the argument). Below a checked
//! frame follow at most `MAX_UNCHECKED_DEPTH + 1` unchecked private entries,
//! the runtime's C frames of their calls, and, through a call back, at most
//! `MAX_UNCHECKED_DEPTH + 1` strictly bounded frames that call only quiet
//! runtime functions. They fit in the `STACK_GUARD_RESERVE` of
//! runtime/102_stack_guard.c that the limit keeps below it.
//!
//! This is the leaf-call optimization of *Engineering a Compiler*, 2nd ed.,
//! §10.4.2, extended from leaves to calls whose depth is bounded.

use crate::runtime_abi::{AbiRuntimeTable, Runtime};
use crate::stack_guard::{direct_callees, remove_stack_check, StackCheck};
use clojure_ir::{Effects, RuntimeTable};
use cranelift_codegen::Context;
use cranelift_module::{FuncId, Module};
use cranelift_object::ObjectModule;
use std::collections::{BTreeSet, HashMap, HashSet};

/// The deepest chain of generated calls below a bounded function, counted
/// in calls: a function that calls only the runtime has depth 0.
pub(super) const MAX_UNCHECKED_DEPTH: usize = 8;

/// The emitted body of one function, not yet defined, and the stack check
/// it kept after the leaf test.
pub(super) struct Body {
    /// The context of the finalized Cranelift function.
    pub(super) context: Context,
    /// The stack check of its entry, if it still has one.
    pub(super) check: Option<StackCheck>,
    /// Whether it is a private entry (#512).
    pub(super) private: bool,
}

/// The runtime functions declared in `object` whose calls cannot run
/// generated code: those that [`Runtime::cannot_recurse`] names (#1117),
/// and every function whose `effects` column in `runtime/abi.tsv` lacks
/// `io`.
///
/// The derivation of that column (`scripts/runtime_inventory/call_effects.py`)
/// gives every effect to a function that reaches an indirect call, and `io`
/// to one that reaches a symbol outside the runtime, where generated code
/// is; so a function without `io` reaches neither. Its two cuts keep this:
/// the collector's finalizers are C (`gc_finalize`, runtime/10_gc.c), and
/// the raisers throw without returning, as #1117 already accepts.
pub(super) fn quiet_runtime(object: &ObjectModule, runtime: &Runtime) -> HashSet<FuncId> {
    let table = AbiRuntimeTable::shared();
    object
        .declarations()
        .get_functions()
        .filter(|&(id, declaration)| {
            runtime.cannot_recurse(id)
                || table
                    .descriptor(&declaration.linkage_name(id))
                    .is_some_and(|descriptor| !descriptor.minimum.contains(Effects::MAY_PERFORM_IO))
        })
        .map(|(id, _)| id)
        .collect()
}

/// Removes the stack check of every bounded body. `ids[index]` is the
/// function that `bodies[index]` defines, and `quiet` holds the runtime
/// functions of [`quiet_runtime`].
pub(super) fn remove_bounded_checks(bodies: &mut [Body], ids: &[FuncId], quiet: &HashSet<FuncId>) {
    let generated: HashMap<FuncId, usize> = ids
        .iter()
        .enumerate()
        .map(|(index, &id)| (id, index))
        .collect();
    let calls: Vec<_> = bodies
        .iter()
        .map(|body| Calls::of(body, quiet, &generated))
        .collect();
    for (body, bounded) in bodies.iter_mut().zip(bounded(&calls)) {
        if let Some(check) = body.check.take_if(|_| bounded) {
            remove_stack_check(&mut body.context.func, check);
        }
    }
}

/// What the calls of one function reach.
#[derive(Clone, Debug, Default)]
struct Calls {
    /// The generated functions it calls directly, by index.
    generated: BTreeSet<usize>,
    /// Whether every other call is a direct call of a quiet runtime function.
    quiet: bool,
    /// Whether the function is a private entry, which no indirect call
    /// reaches: the IR verifier rejects a value or a dispatch of one (#512).
    private: bool,
}

impl Calls {
    /// The calls of `body`, given the `quiet` runtime functions and the
    /// index of each `generated` function.
    fn of(body: &Body, quiet: &HashSet<FuncId>, generated: &HashMap<FuncId, usize>) -> Self {
        let mut calls = Self {
            generated: BTreeSet::new(),
            quiet: true,
            private: body.private,
        };
        let Some(callees) = direct_callees(&body.context.func) else {
            calls.quiet = false;
            return calls;
        };
        for id in callees.iter().filter(|id| !quiet.contains(id)) {
            match generated.get(id) {
                Some(&index) => {
                    calls.generated.insert(index);
                }
                None => calls.quiet = false,
            }
        }
        calls
    }
}

/// The depth of a bounded function and whether it is strictly bounded.
#[derive(Clone, Copy)]
struct Bound {
    depth: usize,
    strict: bool,
}

/// Which functions are bounded, given the calls of each, by index.
///
/// A function is strictly bounded when all its calls are quiet and its
/// generated callees are strictly bounded; a private entry is also bounded
/// when its generated callees are bounded in either way, whatever else it
/// calls. The depth is 0 without generated callees and `1 + ` the deepest
/// callee's depth otherwise, at most [`MAX_UNCHECKED_DEPTH`].
///
/// No cycle runs through unchecked frames only. A cycle of direct calls
/// never gets a depth. A cycle through a runtime call or an indirect call
/// enters a generic entry, so it is never a private entry; unchecked, that
/// entry is strictly bounded, and so is every function it reaches, which
/// calls neither back.
///
/// Each round assigns at least one new bound or stops, so the fixed point
/// ends after at most `calls.len()` rounds.
fn bounded(calls: &[Calls]) -> Vec<bool> {
    let mut bounds: Vec<Option<Bound>> = vec![None; calls.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for (index, function) in calls.iter().enumerate() {
            if bounds[index].is_some() {
                continue;
            }
            let bound = bound(function, &bounds).filter(|bound| bound.depth <= MAX_UNCHECKED_DEPTH);
            if bound.is_some() {
                bounds[index] = bound;
                changed = true;
            }
        }
    }
    bounds.iter().map(Option::is_some).collect()
}

/// The bound of `function`, or `None` while one of its generated callees
/// has none or when it is neither strictly bounded nor a private entry.
fn bound(function: &Calls, bounds: &[Option<Bound>]) -> Option<Bound> {
    let start = Bound {
        depth: 0,
        strict: function.quiet,
    };
    let bound = function
        .generated
        .iter()
        .try_fold(start, |bound, &callee| {
            let callee = bounds.get(callee).copied().flatten()?;
            Some(Bound {
                depth: bound.depth.max(callee.depth + 1),
                strict: bound.strict && callee.strict,
            })
        })?;
    (bound.strict || function.private).then_some(bound)
}

#[cfg(test)]
#[path = "../../tests/unit/stack_checks/mod.rs"]
mod tests;

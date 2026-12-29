//! Root plan of the IR backend (#507, #510).
//!
//! GC: the collector may run at every safepoint, such as the slow path of a
//! checked operation, and a heap value live across one must be in a root.
//! The backend plans its roots with `clojure-ir`'s [`plan_roots`]:
//! - each heap-capable value live across a safepoint gets its own slot, except
//!   an argument loaded from `argv`, which the caller roots;
//! - its `RootStore` comes right after its definition when a loop that does
//!   not contain the definition needs it, else right before each safepoint
//!   that needs it, or, at a checked operation, a `SlowPathRootStore` that the
//!   emitter writes on the slow path only.
//!
//! The strict verifier then proves on every path that each such value is the
//! content of its slot at each safepoint it crosses. The emitter opens one
//! frame of those slots in the entry, before any branch, and leaves it at
//! every return.

use clojure_ir::{plan_roots, verify_function, Function, VerifyOptions};

/// `function` with its root plan: `root_slots` and the `RootStore` of each
/// planned value, replacing any it had. The verifier must prove the plan
/// with `require_root_plan`.
///
/// # Errors
///
/// The verifier's reason when the planned function fails the proof, which
/// `plan_roots` excludes for a verified function.
pub(super) fn plan(function: &Function) -> Result<Function, String> {
    let mut planned = function.clone();
    plan_roots(&mut planned);
    let strict = VerifyOptions {
        require_root_plan: true,
    };
    verify_function(&planned, strict)
        .map_err(|error| format!("plano de raízes rejeitado pelo verificador: {error}"))?;
    Ok(planned)
}

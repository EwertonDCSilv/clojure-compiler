//! The translation unit of one runtime module (#1210).
//!
//! The runtime is one ordered amalgamation ([`crate::RUNTIME_C`]). Built per
//! module, each module compiles on its own: [`module_source`] gives the
//! shared fragments ([`SHARED_FRAGMENTS`]: types, the generated-code ABI and
//! the internal entry points) followed by the module's fragments, under
//! `CLJN_SPLIT_RUNTIME`, which gives the internal entry points hidden global
//! linkage (`runtime/00_types.c`). The CLI caches each module's object on
//! its own, so a change to one module does not rebuild the others.
//!
//! INVARIANT: a module's translation unit refers to another module only
//! through the internal entry points of `runtime/02_internal.c` and the ABI
//! of `runtime/01_abi.c`; the inventory test checks the declarations.

use super::RuntimeModule;
use crate::{RUNTIME_C, RUNTIME_FRAGMENTS};

/// The fragments every module translation unit starts with, in order.
pub const SHARED_FRAGMENTS: &[&str] = &["00_types.c", "01_abi.c", "02_internal.c"];

/// The macro that selects the per-module linkage of the internal entry points.
const SPLIT_DEFINE: &str = "#define CLJN_SPLIT_RUNTIME 1\n";

/// The source of runtime fragment `file`, such as `10_gc.c`, or `None` when
/// the runtime has no such fragment.
pub fn fragment_source(file: &str) -> Option<&'static str> {
    let mut offset = 0;
    for &(path, len) in RUNTIME_FRAGMENTS {
        if path.rsplit('/').next() == Some(file) {
            return Some(&RUNTIME_C[offset..offset + len]);
        }
        offset += len;
    }
    None
}

/// The C translation unit of `module`: the shared fragments, then the
/// module's own, under `CLJN_SPLIT_RUNTIME`.
///
/// # Panics
///
/// When the manifest names a fragment the runtime does not embed; the
/// manifest tests check that every fragment exists.
pub fn module_source(module: &RuntimeModule) -> String {
    let own = module
        .fragments
        .iter()
        .filter(|file| !SHARED_FRAGMENTS.contains(file));
    let mut source = String::from(SPLIT_DEFINE);
    for file in SHARED_FRAGMENTS.iter().chain(own) {
        // INVARIANT: every manifest fragment is embedded (runtime_modules tests).
        source.push_str(fragment_source(file).expect("embedded runtime fragment"));
    }
    source
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_modules/source/mod.rs"]
mod tests;

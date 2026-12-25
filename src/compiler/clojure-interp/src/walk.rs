//! Build-time `clojure.walk` for macro helpers (#1227).
//!
//! cats' `mlet`, which state-flow uses, rewrites its bindings with
//! `walk/prewalk` while it expands. [`WALK_CLJ`] defines `walk`, `prewalk`,
//! `postwalk`, `prewalk-replace`, `postwalk-replace`, `keywordize-keys`,
//! `stringify-keys` and `macroexpand-all` (#1153) in the interpreted subset; [`load_bootstrap`] stores each
//! under its qualified name, which [`crate::Interp`] resolves through the
//! current namespace's aliases, as it does for [`crate::strings`]. Walks are
//! eager, and the compiled program's own `clojure.walk` is a separate,
//! compiled namespace with the same results.

use crate::Interp;
use clojure_value::Value;

/// Bootstrap source of `clojure.walk`: a map from each name to its function.
pub const WALK_CLJ: &str = include_str!("walk.clj");

/// Evaluates [`WALK_CLJ`] and stores each function as `clojure.walk/<name>`.
///
/// # Errors
///
/// Returns the evaluation message of the embedded source, or a message when it
/// does not evaluate to a map of names to functions.
pub(crate) fn load_bootstrap(it: &mut Interp) -> Result<(), String> {
    let table = it.eval_source("walk.clj", WALK_CLJ).map_err(|e| e.msg)?;
    let Value::Map(entries) = table else {
        return Err("walk.clj deve produzir um mapa".into());
    };
    for (name, function) in entries.iter() {
        let Value::Str(name) = name else {
            return Err("walk.clj: nome deve ser string".into());
        };
        it.define(format!("clojure.walk/{name}"), function.clone());
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/walk/mod.rs"]
mod tests;

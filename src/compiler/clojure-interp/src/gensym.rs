//! Generated-name numbering for `gensym` and internal macro expansions (#247).
//!
//! The CLI expands each namespace's macros in its own [`crate::Interp`], and
//! expansions from different namespaces nest inside one compiled form. A
//! [`GensymCounter`] shared by every interpreter of one build therefore keeps
//! generated names distinct across interpreters; separate counters would restart
//! and let one macro's local capture another's. Numbering restarts with each
//! counter, so a build's expansion is deterministic.

use crate::{Interp, CORE_CLJ};
use clojure_syntax::Name;
use clojure_value::{print_str, Value};
use std::cell::Cell;
use std::rc::Rc;

/// Source of generated-name numbers; clones share the same sequence.
///
/// INVARIANT: [`GensymCounter::next`] never returns the same number twice for
/// clones of one counter. The interpreter is single-threaded, so `Rc<Cell<_>>`
/// suffices.
#[derive(Clone, Debug, Default)]
pub struct GensymCounter(Rc<Cell<u64>>);

impl GensymCounter {
    /// Returns the next number of the shared sequence, starting at 1.
    pub fn next(&self) -> u64 {
        let next = self.0.get() + 1;
        self.0.set(next);
        next
    }
}

impl Interp {
    /// Creates an interpreter with the bootstrap core whose `gensym` and internal
    /// expansions draw numbers from `counter`.
    ///
    /// Interpreters of one build share a counter so that generated names never
    /// repeat across them.
    ///
    /// # Errors
    ///
    /// Returns the user-facing message from a failure in the embedded core.
    pub fn with_core_and_gensym(counter: GensymCounter) -> Result<Interp, String> {
        let mut it = Interp::with_gensym(counter);
        it.eval_source("core.clj", CORE_CLJ).map_err(|e| e.msg)?;
        crate::strings::load_bootstrap(&mut it)?;
        crate::walk::load_bootstrap(&mut it)?;
        it.record_core_globals();
        // The core declares `clojure.core`; user code starts in `user`.
        it.set_namespace("user");
        Ok(it)
    }
}

/// `(gensym)` and `(gensym prefix)`: a fresh unqualified symbol.
///
/// The name is `G__N` without a prefix, or the prefix's `str` form followed by
/// `N`, as on the JVM.
///
/// # Errors
///
/// Returns a Portuguese message when called with more than one argument.
pub(crate) fn gensym(counter: &GensymCounter, args: &[Value]) -> Result<Value, String> {
    let prefix = match args {
        [] => "G__".to_string(),
        [prefix] => print_str(prefix),
        _ => {
            return Err(format!(
                "gensym requer 0 ou 1 argumento, recebeu {}",
                args.len()
            ))
        }
    };
    Ok(Value::symbol(Name::simple(format!(
        "{prefix}{}",
        counter.next()
    ))))
}

/// `(__cljn-gensym-next)`: the next number of the `gensym` sequence, as
/// the runtime's `cljn_gensym_next` gives the compiled core (#1281).
///
/// # Errors
///
/// Returns a Portuguese message when called with arguments.
pub(crate) fn gensym_next(counter: &GensymCounter, args: &[Value]) -> Result<Value, String> {
    if !args.is_empty() {
        return Err("__cljn-gensym-next não recebe argumentos".to_string());
    }
    Ok(Value::Int(
        i64::try_from(counter.next()).unwrap_or(i64::MAX),
    ))
}

#[cfg(test)]
#[path = "../tests/unit/gensym/mod.rs"]
mod tests;

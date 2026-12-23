//! Threading macros for the user-macro stage (issue #379).
//!
//! The CLI expands user macros before semantic analysis, while the analyzer
//! expands core macros such as `->` afterwards. A user macro written as a
//! threading step, `(-> ctx (bind *x* v))`, would then be called with only the
//! arguments written in the step. The JVM expands the outer form first, so
//! [`expand_threading`] lets the user-macro stage thread one call before it
//! expands the steps. The analyzer later sees only the threaded calls.
//!
//! Locals generated here are named `__cljn_mx_<prefix>_<n>`, disjoint from the
//! analyzer's own `__cljn_<prefix>_<n>` names, so the two stages cannot capture
//! each other's bindings.

use super::basic::thread_into;
use clojure_span::Span;
use clojure_syntax::SForm;

/// The threading macros the user-macro stage expands first.
pub const THREADING_MACROS: [&str; 6] = ["->", "->>", "some->", "some->>", "cond->", "cond->>"];

/// Expands threading macro call `(name args...)` once, or returns `None` when
/// `name` is not in [`THREADING_MACROS`] or the call is malformed, leaving it
/// to the analyzer's diagnostics. `counter` numbers the generated locals and
/// must persist across the calls of one expansion stage.
pub fn expand_threading(
    name: &str,
    args: &[SForm],
    span: Span,
    counter: &mut u64,
) -> Option<SForm> {
    match name {
        "->" | "->>" => {
            let (first, steps) = args.split_first()?;
            let thread_first = name == "->";
            Some(steps.iter().fold(first.clone(), |expr, step| {
                thread_into(step, expr, thread_first, span)
            }))
        }
        "some->" | "some->>" | "cond->" | "cond->>" => {
            let mut gensym = |prefix: &str| {
                *counter += 1;
                format!("__cljn_mx_{prefix}_{counter}")
            };
            super::conditional::expand(name, args, span, &mut gensym)
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macros/threading/mod.rs"]
mod tests;

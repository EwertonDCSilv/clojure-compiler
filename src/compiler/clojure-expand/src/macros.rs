//! Core-macro expanders shared by the compiled pipeline and the CLI's
//! user-macro stage.
//!
//! Each submodule rewrites one family of `clojure.core` macros into special
//! forms and core calls, following the Clojure 1.12.5 macro. An expander takes
//! the macro name, its operands, the call span and a [`Gensym`] source, and
//! returns the expansion, or `None` for another name or a malformed call (which
//! then stays unexpanded so semantic analysis can report it).
//!
//! The expanders do not decide whether a head names the core macro: the caller
//! classifies it first with [`crate::classify_head`] (ADR-0029). They are pure
//! form rewrites with no access to analyzer or interpreter state.
//!
//! - [`basic`]: `when`, `when-not`, `if-not`, `cond`, `and`, `or`, `->`, `->>`,
//!   `doto` and the variadic `dissoc`;
//! - [`conditional`]: binding conditionals, conditional threading, `condp`,
//!   `case` and the other conditional macros;
//! - [`loops`]: `dotimes`, `while`, `areduce` and `amap`;
//! - [`comprehension`]: `for` and `doseq`;
//! - [`fn_conditions`]: `:pre`/`:post` condition maps of `fn` and `defn`;
//! - [`named_fn`]: a named `fn` bound to itself;
//! - [`case_star`]: the `case*` special form written by macros;
//! - [`letfn`]: `letfn` and `letfn*`;
//! - [`reify`]: `reify` of `clojure.lang.IReduceInit`;
//! - [`host_macros`]: `time`, `memfn`, `locking` and `with-redefs`;
//! - [`proxy`]: `proxy` of a `ThreadLocal`;
//! - [`threading`]: one threading step for the user-macro stage.

pub mod basic;
pub mod case_star;
pub mod comprehension;
pub mod conditional;
pub mod fn_conditions;
pub mod host_macros;
pub mod letfn;
pub mod loops;
pub mod named_fn;
pub mod proxy;
pub mod reify;
pub mod threading;

use clojure_syntax::{Form, SForm};

/// A source of fresh local names: called with a prefix, it returns a name no
/// other call of the same expansion stage returns.
pub type Gensym<'a> = dyn FnMut(&str) -> String + 'a;

/// Counts the leading name, docstring and attribute-map forms of a `fn`,
/// `defn` or `defn-` before its methods.
pub fn prefix_len(args: &[SForm]) -> usize {
    args.iter()
        .take_while(|form| {
            matches!(
                form.node.strip_meta(),
                Form::Symbol(_) | Form::Str(_) | Form::Map(_)
            )
        })
        .count()
}

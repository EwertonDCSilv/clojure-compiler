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
//!   `declare` and the other conditional macros;
//! - [`case`]: `case`, with the JVM's `case*` table from `case_table` and
//!   `jvm_hash`;
//! - [`loops`]: `dotimes`, `while`, `areduce` and `amap`;
//! - [`comprehension`]: `for` and `doseq`;
//! - [`fn_conditions`]: `:pre`/`:post` condition maps of `fn` and `defn`;
//! - [`named_fn`]: a named `fn` bound to itself;
//! - [`case_star`]: the `case*` special form written by macros;
//! - [`letfn`]: `letfn` and `letfn*`;
//! - [`reify`]: `reify` of `clojure.lang.IReduceInit`;
//! - [`host_macros`]: `time`, `memfn`, `locking` and `with-redefs`;
//! - [`proxy`]: `proxy` of a `ThreadLocal`;
//! - [`definline`]: `definline` with a syntax-quote template;
//! - [`threading`]: one threading step for the user-macro stage.
//!
//! [`expand`] tries every family in one fixed order, and [`CORE_MACROS`] names
//! the core macros it owns. Consumers expand those names only through it:
//! a gate test fails when a consumer crate matches one of them by name (#1154).

pub mod basic;
pub mod case;
pub mod case_star;
mod case_table;
pub mod comprehension;
pub mod conditional;
pub mod definline;
mod exact_number;
pub mod fn_conditions;
pub mod host_macros;
mod jvm_hash;
pub mod letfn;
pub mod loops;
pub mod named_fn;
pub mod proxy;
pub mod reify;
pub mod threading;

use clojure_span::Span;
use clojure_syntax::{Form, SForm};

/// The core macros whose expansion this module owns (#1154). `fn`, `defn` and
/// `defn-`, which [`expand`] rewrites only for a name or condition map, and the
/// `dissoc` function are not listed: their other forms belong to
/// [`crate::destructure`] and to the analyzer's primitives.
pub const CORE_MACROS: [&str; 44] = [
    "when",
    "when-not",
    "if-not",
    "cond",
    "and",
    "or",
    "->",
    "->>",
    "doto",
    "for",
    "doseq",
    "when-let",
    "if-let",
    "when-some",
    "if-some",
    "cond->",
    "cond->>",
    "some->",
    "some->>",
    "condp",
    "when-first",
    "as->",
    "lazy-cat",
    "declare",
    "comment",
    "assert",
    "case",
    "delay",
    "lazy-seq",
    "future",
    "time",
    "memfn",
    "locking",
    "with-redefs",
    "letfn",
    "letfn*",
    "dotimes",
    "while",
    "areduce",
    "amap",
    "case*",
    "reify",
    "proxy",
    "definline",
];

/// One expansion step of core form `name` with operands `args`, from the
/// first family that rewrites it, or `None` for another name or a malformed
/// call. `gensym` names the generated locals.
pub fn expand(name: &str, args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    conditional::expand(name, args, span, gensym)
        .or_else(|| comprehension::expand(name, args, span, gensym))
        .or_else(|| fn_conditions::expand(name, args, span))
        .or_else(|| named_fn::expand(name, args, span, gensym))
        .or_else(|| case_star::expand(name, args, span))
        .or_else(|| letfn::expand(name, args, span, gensym))
        .or_else(|| reify::expand(name, args, span, gensym))
        .or_else(|| loops::expand(name, args, span, gensym))
        .or_else(|| host_macros::expand(name, args, span, gensym))
        .or_else(|| proxy::expand(name, args, span))
        .or_else(|| definline::expand(name, args, span))
        .or_else(|| basic::expand(name, args, span, gensym))
}

/// A source of fresh local names, the JVM's `(gensym prefix)`: called with a
/// prefix such as `G__` or `vec__`, it returns that prefix followed by a number
/// no other call of the same expansion stage returns. An expansion names its
/// locals as the Clojure 1.12.5 macro does (#1232): with [`auto_gensym`] where
/// the macro writes `stem#`, and with a plain prefix where it calls `gensym`.
/// A consumer may still decorate the name, as the analyzer's internal one does.
pub type Gensym<'a> = dyn FnMut(&str) -> String + 'a;

/// The name of the JVM auto-gensym `stem#`, `stem__N__auto__`, drawn from
/// `gensym`.
pub fn auto_gensym(gensym: &mut Gensym<'_>, stem: &str) -> String {
    format!("{}__auto__", gensym(&format!("{stem}__")))
}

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

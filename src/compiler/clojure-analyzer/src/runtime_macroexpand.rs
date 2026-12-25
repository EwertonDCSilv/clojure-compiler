//! `macroexpand-1` and `macroexpand` in compiled code (#1297).
//!
//! A compiled program carries no macro table and no expander, so the core
//! macro expander ([`crate::expand`]) folds each call at build time:
//!
//! - With a quoted literal form, `(macroexpand-1 'form)` becomes the quoted
//!   one-step expansion that the shared core expanders
//!   ([`clojure_expand::macros::expand`]) give, and `(macroexpand 'form)` the
//!   quoted fixed point. A form whose head names no `clojure.core` macro is
//!   returned as it is. The build's macro stage has already folded calls on
//!   the program's own macros, so a quoted call that reaches here names none.
//! - A core macro without a shared expander, such as `defn`, and a form
//!   computed at run time become a call to the compiled core's
//!   `__cljn-macroexpand`. It returns a form whose head names no macro of
//!   [`CORE_MACRO_NAMES`] as it is, `identical?` to the argument as on the JVM,
//!   and throws an `ex-info` that names the macro otherwise.
//!
//! [`is_core_macro`] and [`macro_resolution_table`] also serve `(var and)`
//! and `(resolve 'and)`, which name the Var of a core macro (#1301).
//!
//! The expansion of a literal is computed once, at build time, so generated
//! names carry the expander's numbering instead of the JVM's.

use clojure_expand::macros::Gensym;
use clojure_expand::NsEnv;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::BTreeMap;

/// The public macros of `clojure.core` in Clojure 1.12.5, read from
/// `(ns-publics 'clojure.core)` with `:macro` metadata.
pub(crate) const CORE_MACRO_NAMES: [&str; 79] = [
    "->",
    "->>",
    "..",
    "amap",
    "and",
    "areduce",
    "as->",
    "assert",
    "binding",
    "bound-fn",
    "case",
    "comment",
    "cond",
    "cond->",
    "cond->>",
    "condp",
    "declare",
    "definline",
    "definterface",
    "defmacro",
    "defmethod",
    "defmulti",
    "defn",
    "defn-",
    "defonce",
    "defprotocol",
    "defrecord",
    "defstruct",
    "deftype",
    "delay",
    "doseq",
    "dosync",
    "dotimes",
    "doto",
    "extend-protocol",
    "extend-type",
    "fn",
    "for",
    "future",
    "gen-class",
    "gen-interface",
    "if-let",
    "if-not",
    "if-some",
    "import",
    "io!",
    "lazy-cat",
    "lazy-seq",
    "let",
    "letfn",
    "locking",
    "loop",
    "memfn",
    "ns",
    "or",
    "proxy",
    "proxy-super",
    "pvalues",
    "refer-clojure",
    "reify",
    "some->",
    "some->>",
    "sync",
    "time",
    "vswap!",
    "when",
    "when-first",
    "when-let",
    "when-not",
    "when-some",
    "while",
    "with-bindings",
    "with-in-str",
    "with-loading-context",
    "with-local-vars",
    "with-open",
    "with-out-str",
    "with-precision",
    "with-redefs",
];

/// The bound on the steps of one `macroexpand`, past which the form is
/// left to the run-time helper.
const MAX_STEPS: usize = 256;

/// How many steps a call takes: `macroexpand-1` one, `macroexpand` until
/// the head names no macro.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Steps {
    /// `macroexpand-1`.
    Once,
    /// `macroexpand`.
    Fully,
}

impl Steps {
    /// The steps of the call `name`, or `None` for another name.
    pub(crate) fn of(name: &str) -> Option<Self> {
        match name {
            "macroexpand-1" => Some(Self::Once),
            "macroexpand" => Some(Self::Fully),
            _ => None,
        }
    }
}

/// The build-time replacement of `(macroexpand-1 arg)` or `(macroexpand arg)`
/// with operands `args` at `span`, or `None` for another arity, which the
/// analyzer then reports. `gensym` names the locals of core expansions.
pub(crate) fn fold(
    steps: Steps,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Option<SForm> {
    let [arg] = args else {
        return None;
    };
    let Some(form) = quoted(arg) else {
        return Some(run_time_call(arg.clone(), span));
    };
    match expand_literal(steps, form.clone(), gensym) {
        Some(expanded) => Some(quote(expanded, span)),
        None => Some(run_time_call(quote(form.clone(), span), span)),
    }
}

/// The expansion of literal `form` in `steps`: the form itself when its head
/// names no core macro, or `None` when a step needs a macro without a shared
/// expander.
fn expand_literal(steps: Steps, mut form: SForm, gensym: &mut Gensym<'_>) -> Option<SForm> {
    for _ in 0..MAX_STEPS {
        let Some((name, operands)) = core_macro_call(&form) else {
            return Some(form);
        };
        let span = form.span;
        form = clojure_expand::macros::expand(name, operands, span, gensym)?;
        if steps == Steps::Once {
            return Some(form);
        }
    }
    None
}

/// The core macro name and operands of `form` when it is a list whose head
/// names a `clojure.core` macro, unqualified or core-qualified.
fn core_macro_call(form: &SForm) -> Option<(&'static str, &[SForm])> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let (head, operands) = items.split_first()?;
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    if !is_core_macro(name) {
        return None;
    }
    let macro_name = CORE_MACRO_NAMES.iter().find(|m| **m == name.name)?;
    Some((macro_name, operands))
}

/// The form `arg` quotes, when it is `(quote form)`.
fn quoted(arg: &SForm) -> Option<&SForm> {
    let Form::List(items) = arg.node.strip_meta() else {
        return None;
    };
    match items.as_slice() {
        [head, form] if matches!(head.node.strip_meta(), Form::Symbol(n) if is_quote(n)) => {
            Some(form)
        }
        _ => None,
    }
}

/// Whether `name` is `quote` or `clojure.core/quote`.
fn is_quote(name: &Name) -> bool {
    name.name == "quote" && name.ns.as_deref().is_none_or(|ns| ns == "clojure.core")
}

/// `(quote form)` at `span`.
fn quote(form: SForm, span: Span) -> SForm {
    let head = Spanned::new(Form::Symbol(Name::simple("quote")), span);
    Spanned::new(Form::List(vec![head, form]), span)
}

/// `(quote #{-> ->> ...})` at `span`: the set of [`CORE_MACRO_NAMES`] as
/// unqualified symbols, the table the compiled core's run-time checks take.
pub(crate) fn macro_table(span: Span) -> SForm {
    let symbol = |name: &str| Spanned::new(Form::Symbol(Name::simple(name)), span);
    let names = CORE_MACRO_NAMES.iter().map(|name| symbol(name)).collect();
    quote(Spanned::new(Form::Set(names), span), span)
}

/// `(quote {name core-name ...})` at `span`: the core macro each symbol names
/// for `resolve` in a namespace with core mappings `env` and `:rename`s
/// `renames` (new name, `clojure.core` name) (#1301). Every
/// `clojure.core/m` names `m`; an unqualified `m` names it unless the
/// namespace excludes or renames it; a rename of a core macro names it.
pub(crate) fn macro_resolution_table(env: &NsEnv, renames: &[(&str, &str)], span: Span) -> SForm {
    // Keyed by (namespace, name), so the printed table is deterministic.
    let mut table: BTreeMap<(Option<&str>, &str), &str> = BTreeMap::new();
    for name in CORE_MACRO_NAMES {
        table.insert((Some("clojure.core"), name), name);
        if !env.shadows_core(name) {
            table.insert((None, name), name);
        }
    }
    for (new, original) in renames {
        if let Some(name) = CORE_MACRO_NAMES.iter().find(|name| *name == original) {
            table.insert((None, new), name);
        }
    }
    let symbol = |name: Name| Spanned::new(Form::Symbol(name), span);
    let key = |(ns, name): (Option<&str>, &str)| match ns {
        Some(ns) => Name::qualified(ns, name),
        None => Name::simple(name),
    };
    let entries = table
        .into_iter()
        .map(|(k, name)| (symbol(key(k)), symbol(Name::simple(name))))
        .collect();
    quote(Spanned::new(Form::Map(entries), span), span)
}

/// Whether `name`, unqualified or `clojure.core`-qualified, names one of
/// [`CORE_MACRO_NAMES`].
pub(crate) fn is_core_macro(name: &Name) -> bool {
    name.ns.as_deref().is_none_or(|ns| ns == "clojure.core")
        && CORE_MACRO_NAMES.contains(&name.name.as_str())
}

/// `(clojure.core/__cljn-macroexpand arg (quote #{macro...}))`, the run-time
/// check of a form the build cannot expand.
fn run_time_call(arg: SForm, span: Span) -> SForm {
    let table = macro_table(span);
    let helper = Spanned::new(
        Form::Symbol(Name::qualified("clojure.core", "__cljn-macroexpand")),
        span,
    );
    Spanned::new(Form::List(vec![helper, arg, table]), span)
}

#[cfg(test)]
#[path = "../tests/unit/runtime_macroexpand/mod.rs"]
mod tests;

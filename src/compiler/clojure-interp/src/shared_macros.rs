//! Core macros the interpreter expands through the shared expanders of
//! `clojure-expand` (ADR-0029, #1220), and the shared destructuring of `let`,
//! `loop` and `fn` (#1150).
//!
//! The compiled pipeline and the interpreter must expand a core macro to the
//! same form. [`SHARED_MACROS`] lists the macros this interpreter takes from
//! [`clojure_expand::macros`] instead of a copy of its own; the list grows as
//! the interpreter moves onto the shared engine (#1151): the conditionals,
//! threading, `cond`/`and`/`or`, `condp`, `case`, `dotimes`, `while` and
//! `letfn` and `assert` (#1154), `delay` and `future` (#1237), `lazy-seq` and
//! `lazy-cat` (#1198), and `for` and `doseq` (#1199), whose expansions build
//! lazy seqs and fold with `reduce` and `reduced`, and `areduce` and `amap`
//! (#1251), whose expansions `macroexpand-1` returns as the JVM does; the
//! interpreter has no arrays to run them on. The expansion is then
//! evaluated like any other form, so it must use only forms the interpreter
//! evaluates. `case` becomes the JVM's `let` of a `G__N` local around a
//! `case*` table, and `letfn` the JVM's `letfn*` (#1232); both special forms
//! are listed here too, so their shared lowering (an `if` chain over `=`, and
//! cells filled before the body) is what the interpreter evaluates. Generated
//! locals carry the JVM's names: `prefix` + a number for a `gensym` prefix,
//! `stem__N__auto__` for an auto-gensym. `with-open` takes the analyzer's
//! lowering, [`clojure_expand::with_open`] (#1358).
//!
//! [`Interp::expand_destructuring`] rewrites a `let`, `loop` or `fn` whose
//! bindings or parameters hold patterns with
//! [`clojure_expand::destructure`], the expansion the analyzer uses, so both
//! engines read vectors with `nth`, maps with `get` and evaluate `:or`
//! defaults the same way. The star forms then bind only simple symbols.

use crate::{Control, EvalError, Interp};
use clojure_span::Span;
use clojure_syntax::SForm;

/// The core macros expanded by [`Interp::expand_shared`] (#1220, #1151).
pub(crate) const SHARED_MACROS: [&str; 38] = [
    "for",
    "doseq",
    "lazy-seq",
    "lazy-cat",
    "delay",
    "future",
    "when",
    "when-not",
    "if-not",
    "cond",
    "and",
    "or",
    "->",
    "->>",
    "doto",
    "if-let",
    "when-let",
    "if-some",
    "when-some",
    "cond->",
    "cond->>",
    "some->",
    "some->>",
    "as->",
    "condp",
    "when-first",
    "declare",
    "comment",
    "case",
    "case*",
    "letfn*",
    "dotimes",
    "while",
    "areduce",
    "amap",
    "letfn",
    "assert",
    // A template is evaluated symbolically, as in the analyzer (#1303).
    "definline",
];

/// The forms the analyzer lowers itself, which the interpreter expands with
/// the same shared lowering: `with-open` (#1358).
const LOWERED_FORMS: [&str; 1] = ["with-open"];

/// Whether [`Interp::expand_shared`] expands `name`.
pub(crate) fn expands(name: &str) -> bool {
    SHARED_MACROS.contains(&name) || LOWERED_FORMS.contains(&name)
}

/// The names [`Interp::expand_shared`] expands.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    SHARED_MACROS.into_iter().chain(LOWERED_FORMS)
}

/// `(with-open bindings body...)` as the analyzer lowers it, wrapped in a
/// `do`, each resource closed by the compiled core's
/// `__cljn-with-open-close` (#1358).
///
/// # Errors
///
/// The grammar error of a malformed call, at its span.
fn with_open(args: &[SForm], span: Span) -> Result<SForm, Control> {
    let closer = clojure_syntax::Form::Symbol(clojure_syntax::Name::qualified(
        "clojure.core",
        "__cljn-with-open-close",
    ));
    let body = clojure_expand::with_open::lower(args, span, &closer)
        .map_err(|(message, at)| Control::Err(EvalError::at(message, at)))?;
    let head = SForm::new(clojure_syntax::Form::sym("do"), span);
    Ok(SForm::new(
        clojure_syntax::Form::List(std::iter::once(head).chain(body).collect()),
        span,
    ))
}

impl Interp {
    /// Expands shared core macro `name` with its operands `args`, trying the
    /// expanders in the analyzer's order. Generated locals come from this
    /// interpreter's gensym counter.
    ///
    /// # Errors
    ///
    /// A call the shared expander rejects as malformed, such as `(case)`.
    pub(crate) fn expand_shared(
        &mut self,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<SForm, Control> {
        if name == "with-open" {
            return with_open(args, span);
        }
        let counter = self.gensym.clone();
        let mut gensym = |prefix: &str| format!("{prefix}{}", counter.next());
        clojure_expand::macros::expand(name, args, span, &mut gensym)
            .ok_or_else(|| Control::Err(EvalError::at(malformed_message(name, args, span), span)))
    }

    /// The destructuring expansion of `(name args...)` when `name` is `let`,
    /// `loop` or `fn` and a binding or parameter is a pattern, or `None` when
    /// the form binds only simple symbols or is another form.
    ///
    /// # Errors
    ///
    /// The diagnostic of the first malformed pattern, with its message and
    /// span, as the analyzer reports it.
    pub(crate) fn expand_destructuring(
        &mut self,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<Option<SForm>, Control> {
        use clojure_expand::destructure;
        let counter = self.gensym.clone();
        let mut gensym = |prefix: &str| format!("{prefix}{}", counter.next());
        let expanded = match name {
            "let" => destructure::expand_let(args, span, &mut gensym),
            "loop" => destructure::expand_loop(args, span, &mut gensym),
            "fn" => clojure_expand::prim_hints::expand_methods(name, args, span, &mut gensym),
            _ => return Ok(None),
        };
        expanded.map_err(|diagnostic| expansion_error(diagnostic, span))
    }

    /// The methods of `(defn args...)` with their `^long`/`^double` hints
    /// coerced, the name tag included (#1530), or `None` when nothing
    /// coerces.
    ///
    /// # Errors
    ///
    /// The E0118 diagnostic of a primitive method with more than four
    /// parameters or a rest parameter.
    pub(crate) fn primitive_defn_methods(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Option<Vec<SForm>>, Control> {
        let counter = self.gensym.clone();
        let mut gensym = |prefix: &str| format!("{prefix}{}", counter.next());
        clojure_expand::prim_hints::defn_methods(args, span, &mut gensym)
            .map_err(|diagnostic| expansion_error(diagnostic, span))
    }
}

/// The interpreter error of the expansion `diagnostic`, at its span or at
/// `span`.
fn expansion_error(diagnostic: clojure_diagnostics::Diagnostic, span: Span) -> Control {
    let at = diagnostic.span.unwrap_or(span);
    Control::Err(EvalError::at(diagnostic.message, at))
}

/// The error of a call to shared macro `name` with operands `args` that its
/// expander rejects; a special form reports the analyzer's diagnostic text.
fn malformed_message(name: &str, args: &[SForm], span: Span) -> String {
    use clojure_expand::macros::{case, case_star, letfn};
    match name {
        "case" => case::error(args, span).message,
        "case*" => case_star::error(args, span).message,
        "letfn*" => letfn::star_error(args, span).message,
        "letfn" => "letfn requer especificações (nome [params] corpo...)".to_owned(),
        "for" | "doseq" => format!("{name} requer pares de bindings"),
        _ => format!("{name}: chamada malformada"),
    }
}

#[cfg(test)]
#[path = "../tests/unit/shared_macros/mod.rs"]
mod tests;

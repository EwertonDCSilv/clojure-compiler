//! Reads the prefix reader macros that wrap exactly one following form.
//!
//! As in Clojure 1.12.5 `LispReader`, quote `'form` reads as `(quote form)`,
//! deref `@form` as `(clojure.core/deref form)`, and var-quote `#'form` as
//! `(var form)`. Trivia and discarded forms may separate the prefix from its
//! form. The operator is a synthetic symbol at the prefix offset; the list
//! spans the prefix through the wrapped form. The reader does not check the
//! wrapped form: `#'1` reads as `(var 1)`, and later stages reject it.
//!
//! A prefix with no form before the end of the source is E0033 over the prefix
//! itself, instead of the generic end-of-file error E0002. Every other prefix
//! that requires a form (`#_`, `^`, syntax-quote, `~`, `~@`, and `##`) reads it
//! through [`Reader::read_required_form`] and reports the same diagnostic.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// A reader macro that wraps the next form in a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrefixForm {
    /// `'form`, read as `(quote form)`.
    Quote,
    /// `@form`, read as `(clojure.core/deref form)`.
    Deref,
    /// `#'form`, read as `(var form)`.
    VarQuote,
}

impl PrefixForm {
    /// The source text of the prefix, as diagnostics quote it.
    fn syntax(self) -> &'static str {
        match self {
            Self::Quote => "'",
            Self::Deref => "@",
            Self::VarQuote => "#'",
        }
    }

    /// The operator the wrapped form is called with.
    fn operator(self) -> Form {
        match self {
            Self::Quote => Form::sym("quote"),
            Self::Deref => Form::Symbol(Name::qualified("clojure.core", "deref")),
            Self::VarQuote => Form::sym("var"),
        }
    }
}

impl Reader<'_> {
    /// Reads `prefix`, which starts at `start`, and the one form it wraps.
    ///
    /// The caller has consumed every prefix character but the last, so `#`
    /// of `#'` but not `'`.
    ///
    /// # Errors
    ///
    /// E0033 over the prefix when only trivia or discarded forms follow it
    /// before the end of the source; otherwise any error of the wrapped form.
    pub(super) fn read_prefix_form(
        &mut self,
        start: u32,
        prefix: PrefixForm,
    ) -> Result<SForm, Diagnostic> {
        self.bump(); // Consume the last prefix character.
        let inner = self.read_required_form(prefix.syntax(), start)?;
        let operator = Spanned::new(prefix.operator(), Span::point(self.src, start));
        Ok(Spanned::new(
            Form::List(vec![operator, inner]),
            self.span_from(start),
        ))
    }

    /// Reads the form required by the prefix `syntax`, which starts at
    /// `prefix_start` and has been consumed.
    ///
    /// Trivia and discarded forms may come first. The prefix span runs from
    /// `prefix_start` to the current position, so it includes anything the
    /// caller read after the prefix itself, such as the metadata of `^:m`.
    ///
    /// # Errors
    ///
    /// E0033 over the prefix span when the source ends before a form;
    /// otherwise any error of the form.
    pub(crate) fn read_required_form(
        &mut self,
        syntax: &str,
        prefix_start: u32,
    ) -> Result<SForm, Diagnostic> {
        let prefix_span = self.span_from(prefix_start);
        self.skip_trivia()?;
        if self.pending.is_empty() && self.peek().is_none() {
            return Err(self.missing_form(syntax, prefix_span));
        }
        self.read_form()
    }

    /// Builds E0033 for the prefix `syntax` at `prefix_span`, which reached the
    /// end of the source without the one form it requires.
    pub(crate) fn missing_form(&self, syntax: &str, prefix_span: Span) -> Diagnostic {
        self.err(
            "E0033",
            format!("`{syntax}` sem form a seguir antes do fim do arquivo"),
            prefix_span,
        )
        .with_help(format!(
            "`{syntax}` precisa de exatamente um form depois dele"
        ))
    }
}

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
//! itself, instead of the generic end-of-file error E0002. The discard `#_`
//! reports the same diagnostic through [`Reader::missing_form`].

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
        let prefix_span = self.span_from(start);
        self.skip_trivia()?;
        if self.peek().is_none() {
            return Err(self.missing_form(prefix.syntax(), prefix_span));
        }
        let inner = self.read_form()?;
        let operator = Spanned::new(prefix.operator(), Span::point(self.src, start));
        Ok(Spanned::new(
            Form::List(vec![operator, inner]),
            self.span_from(start),
        ))
    }

    /// Builds E0033 for the prefix `syntax` at `prefix_span`, which reached the
    /// end of the source without the one form it requires.
    ///
    /// Shared by the wrapping prefixes and the discard `#_`.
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

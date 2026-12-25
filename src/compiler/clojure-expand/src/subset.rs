//! The diagnostic for a construct outside the compilable subset.
//!
//! Expanders in this crate and the analyzer report E0100 with the same help
//! line, which points to the scope specifications, so a user sees one message
//! whichever stage rejects the form.

use clojure_diagnostics::Diagnostic;
use clojure_span::Span;

/// E0100 for a construct outside the compilable subset, with a help line that
/// points to the scope specifications.
pub fn unsupported(msg: impl Into<String>, span: Span) -> Diagnostic {
    Diagnostic::error("E0100", msg)
        .with_span(span)
        .with_help("fora do subconjunto compilável atual; ver specs/LANGUAGE_SCOPE.md e IMPLEMENTATION_PLAN.md")
}

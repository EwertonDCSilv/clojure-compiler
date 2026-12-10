//! Reads the symbolic floating-point values `##Inf`, `##-Inf`, and `##NaN`.
//!
//! As in Clojure 1.12.5 `LispReader.SymbolicValueReader`, `##` is followed by
//! one complete form, so trivia and metadata may precede the name. Only an
//! unqualified symbol naming one of the three values is accepted; any other
//! symbol or form is E0030 over the whole `##...` range. The values become
//! ordinary [`Form::Float`] literals, so later stages see no new form kind.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};

impl Reader<'_> {
    /// Reads the form after `##` and converts it into its float value.
    ///
    /// # Errors
    ///
    /// E0033 over `##` when the source ends before a form; otherwise
    /// propagates the error of the following form, and reports E0030 for a
    /// non-symbol or an unknown name.
    pub(super) fn read_symbolic_value(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // Consume the second '#'.
        let form = self.read_required_form("##", start)?;
        let span = self.span_from(start);
        let name = match form.node.strip_meta() {
            Form::Symbol(name) => name.to_string(),
            other => {
                return Err(self.err("E0030", format!("token inválido `##{other}`"), span));
            }
        };
        symbolic_value(&name)
            .map(|value| Spanned::new(Form::Float(value), span))
            .ok_or_else(|| {
                self.err(
                    "E0030",
                    format!("valor simbólico desconhecido `##{name}`"),
                    span,
                )
            })
    }
}

/// Maps a documented symbolic name to its IEEE-754 value.
///
/// Names are case-sensitive and unqualified: `inf` or `foo/Inf` are unknown.
fn symbolic_value(name: &str) -> Option<f64> {
    match name {
        "Inf" => Some(f64::INFINITY),
        "-Inf" => Some(f64::NEG_INFINITY),
        "NaN" => Some(f64::NAN),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/symbolic_value/mod.rs"]
mod tests;

//! Reads the discard reader macro `#_`, which drops exactly one form.
//!
//! As in Clojure 1.12.5 `LispReader$DiscardReader`, the discarded form is read
//! completely, so it keeps every structural check (delimiters, map parity,
//! duplicate literals, unreadable and reader-eval rejection) and leaves no
//! residue in the enclosing form. Trivia and further discards may separate
//! `#_` from its form, and `#_ #_ a b` drops both forms.
//!
//! Inside `#(...)`, placeholders of a discarded form still count toward the
//! function's parameters: `#(+ 1 #_ %)` takes one argument, as on the JVM,
//! where the argument reader registers `%` while the discarded form is read.
//!
//! `#_` with no form before the end of the source is E0033 over the `#_`.

use crate::{collect_pct, Reader};
use clojure_diagnostics::Diagnostic;

/// Placeholders used by the forms discarded inside the anonymous function
/// being read.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DiscardedArgs {
    /// The highest positional placeholder, where bare `%` counts as 1.
    pub(crate) max_pos: u32,
    /// Whether a discarded form used `%&`.
    pub(crate) has_rest: bool,
}

impl Reader<'_> {
    /// Consumes `#_` at the current position and the one form it discards.
    ///
    /// Records the discarded form's placeholders when an anonymous function
    /// is being read.
    ///
    /// # Errors
    ///
    /// E0033 over `#_` when only trivia or discarded forms follow it before
    /// the end of the source; otherwise any error of the discarded form.
    pub(crate) fn skip_discarded_form(&mut self) -> Result<(), Diagnostic> {
        let start = self.offset();
        self.bump(); // `#`
        self.bump(); // `_`
        let prefix_span = self.span_from(start);
        self.skip_trivia()?;
        if self.peek().is_none() {
            return Err(self.missing_form("#_", prefix_span));
        }
        let discarded = self.read_form()?;
        if let Some(args) = self.discarded_args.as_mut() {
            collect_pct(&discarded, &mut args.max_pos, &mut args.has_rest);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/discard/mod.rs"]
mod tests;

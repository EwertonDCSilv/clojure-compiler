//! Nesting limit of the reader (#93).
//!
//! Every form the reader reads is one level below the form that reads it: the
//! elements of a collection, the operand of a prefix macro (quote, deref,
//! metadata, syntax quote) and the forms inside `#_` and `#?`. A `#_` or `#?`
//! met while skipping trivia takes a level of its own, because skipping reads
//! nested forms without going through `read_form`. A level past
//! [`MAX_NESTING_DEPTH`], counting the top-level form as level 1, is E0046.
//!
//! The bound turns adversarial depth into a diagnostic instead of a stack
//! overflow. It is above the depth Clojure/JVM 1.12.5 reads on its default
//! stack (about 1150 nested vectors) so that no input the JVM reads is rejected.
//! Callers need a stack large enough for the reader and their own recursion at
//! that depth; the CLI runs every command on a dedicated large stack.

use crate::{trivia, Reader};
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;

/// Deepest form level the reader accepts; deeper forms are E0046.
pub const MAX_NESTING_DEPTH: u32 = 2048;

impl Reader<'_> {
    /// Enters the level of the form about to be read.
    ///
    /// # Errors
    ///
    /// Returns E0046, spanning the first character of that form, when the
    /// level would exceed [`MAX_NESTING_DEPTH`]; the level is then unchanged.
    pub(crate) fn enter_nesting(&mut self) -> Result<(), Diagnostic> {
        if self.nesting >= MAX_NESTING_DEPTH {
            let span = self.next_form_span();
            return Err(self.err(
                "E0046",
                format!("aninhamento acima do limite de {MAX_NESTING_DEPTH} níveis do reader"),
                span,
            ));
        }
        self.nesting += 1;
        Ok(())
    }

    /// Leaves the level entered by the matching [`Reader::enter_nesting`].
    pub(crate) fn leave_nesting(&mut self) {
        self.nesting -= 1;
    }

    /// Runs `step` one nesting level down.
    ///
    /// # Errors
    ///
    /// E0046 as [`Reader::enter_nesting`], or the error of `step`.
    pub(crate) fn nested<T>(
        &mut self,
        step: impl FnOnce(&mut Self) -> Result<T, Diagnostic>,
    ) -> Result<T, Diagnostic> {
        self.enter_nesting()?;
        let result = step(self);
        self.leave_nesting();
        result
    }

    /// The span of the character that starts the next form, past separators
    /// and line comments, without consuming input; empty at end of input.
    fn next_form_span(&self) -> Span {
        let mut i = self.pos;
        while let Some(&(_, c)) = self.chars.get(i) {
            if c == ';' {
                while self
                    .chars
                    .get(i)
                    .is_some_and(|&(_, c)| !trivia::ends_line_comment(c))
                {
                    i += 1;
                }
            } else if !trivia::is_separator(c) {
                break;
            }
            i += 1;
        }
        match self.chars.get(i) {
            Some(&(start, c)) => Span::new(self.src, start, start + c.len_utf8() as u32),
            None => Span::new(self.src, self.len, self.len),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/nesting/mod.rs"]
mod tests;

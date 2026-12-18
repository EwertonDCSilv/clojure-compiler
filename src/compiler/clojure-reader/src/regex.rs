//! Reads opaque regex tokens without interpreting the pattern's escape grammar.
//!
//! Backslash protects exactly the next scalar from delimiter recognition; both
//! scalars remain in the pattern. Pattern compilation belongs to the future
//! native regex engine. Every consumed offset remains a UTF-8 source-byte range.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};
use std::sync::Arc;

impl Reader<'_> {
    /// Reads the opening quote after `#` through its matching unescaped quote.
    pub(super) fn read_regex(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump();
        let mut pattern = String::new();
        loop {
            match self.bump() {
                Some('"') => {
                    return Ok(Spanned::new(
                        Form::Regex(Arc::from(pattern)),
                        self.span_from(start),
                    ))
                }
                Some('\\') => {
                    pattern.push('\\');
                    if let Some(escaped) = self.bump() {
                        pattern.push(escaped);
                    } else {
                        return Err(self.regex_eof(start));
                    }
                }
                Some(c) => pattern.push(c),
                None => return Err(self.regex_eof(start)),
            }
        }
    }

    /// E0028 for a regex literal without its closing quote.
    fn regex_eof(&self, start: u32) -> Diagnostic {
        self.err(
            "E0028",
            "literal de regex sem fechamento",
            self.span_from(start),
        )
    }
}

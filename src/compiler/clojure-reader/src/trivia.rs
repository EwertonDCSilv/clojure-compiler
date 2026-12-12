//! Source trivia: whitespace, commas, and line comments.
//!
//! Trivia separates forms without producing any. The whitespace domain mirrors
//! `clojure.lang.LispReader/isWhitespace`, which is `java.lang.Character.isWhitespace`
//! plus the comma, so the same characters separate and terminate tokens on both
//! readers. A line comment (`;` or the `#!` shebang) ends at CR, LF, or EOF, as in
//! `LispReader$CommentReader`; a CRLF pair is the CR terminator followed by
//! whitespace.
//!
//! The byte order mark U+FEFF is not trivia: Clojure 1.12.5 reads it as a symbol
//! constituent, and this reader does the same.

use crate::Reader;

/// Reports whether `c` separates forms the way `Character.isWhitespace` does on
/// the JDK 21 Unicode tables.
///
/// The domain is U+0009..U+000D, the information separators U+001C..U+001F, and
/// every space, line, or paragraph separator except the non-breaking ones
/// (U+00A0, U+2007, U+202F). Unlike [`char::is_whitespace`], NEL (U+0085) and the
/// non-breaking spaces are token constituents.
pub(crate) fn is_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | '\u{1c}'..='\u{20}'
            | '\u{1680}'
            | '\u{2000}'..='\u{2006}'
            | '\u{2008}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// Reports whether `c` separates forms in source: whitespace or a comma.
pub(crate) fn is_separator(c: char) -> bool {
    c == ',' || is_whitespace(c)
}

/// Reports whether `c` ends a line comment.
pub(crate) fn ends_line_comment(c: char) -> bool {
    c == '\n' || c == '\r'
}

impl Reader<'_> {
    /// Consumes whitespace and commas, but not comments.
    pub(crate) fn skip_separators(&mut self) {
        while self.peek().is_some_and(is_separator) {
            self.bump();
        }
    }

    /// Consumes a line comment through its CR or LF terminator, or to EOF.
    ///
    /// The caller has positioned the reader at the comment's opening `;` or `#!`.
    pub(crate) fn skip_line_comment(&mut self) {
        while let Some(c) = self.peek() {
            self.bump();
            if ends_line_comment(c) {
                return;
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/trivia/mod.rs"]
mod tests;

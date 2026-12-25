//! Inline flags and anchors of the build-time regex dialect (#1244).
//!
//! The flags are those of the runtime engine (`99_regex_parse.c`, ADR-0022):
//! `i` folds ASCII case only (Java without `UNICODE_CASE`), `s` lets `.` match
//! line terminators, `m` makes `^` and `$` match at lines, and `x` ignores
//! whitespace and `#` comments. A flag group `(?i)` changes the flags up to the
//! end of the enclosing group; `(?i:…)` changes them inside its body only.

/// The inline flags in effect at one point of a pattern.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Flags {
    /// `i`: ASCII case-insensitive characters and classes.
    pub(super) icase: bool,
    /// `s`: `.` also matches line terminators.
    pub(super) dotall: bool,
    /// `m`: `^` and `$` match at line boundaries.
    pub(super) multiline: bool,
    /// `x`: whitespace and `#` comments are ignored.
    pub(super) comments: bool,
}

impl Flags {
    /// Turns the flag named `letter` on or off; `None` for a letter that names
    /// no flag of the dialect.
    pub(super) fn set(&mut self, letter: char, on: bool) -> Option<()> {
        let flag = match letter {
            'i' => &mut self.icase,
            's' => &mut self.dotall,
            'm' => &mut self.multiline,
            'x' => &mut self.comments,
            _ => return None,
        };
        *flag = on;
        Some(())
    }
}

/// A zero-width assertion, with Java's line rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Anchor {
    /// `\A`, and `^` without `m`: the start of the input.
    Begin,
    /// `\z`: the end of the input.
    End,
    /// `\Z`, and `$` without `m`: the end, or before a final line terminator.
    EndLine,
    /// `^` with `m`: the start, or after a line terminator that is not last.
    LineStart,
    /// `$` with `m`: the end, or before a line terminator.
    LineEnd,
    /// `\b`: between a word and a non-word character.
    Word,
    /// `\B`: not at a word boundary.
    NotWord,
}

/// Whether `c` is whitespace that the `x` flag ignores, as the runtime does.
pub(super) fn is_comment_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0B' | '\x0C')
}

/// Java's line terminators, which `.` does not match and `$` may precede.
pub(super) fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// ASCII lower case of `c`, the only folding of `(?i)`.
pub(super) fn fold(c: char) -> char {
    c.to_ascii_lowercase()
}

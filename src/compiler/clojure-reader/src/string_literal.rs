//! Reads string literals with the escape grammar of Clojure 1.12.5.
//!
//! As in `clojure.lang.LispReader$StringReader`, a string may span lines and
//! accepts the escapes `\t \r \n \\ \" \b \f`, octal `\N`, `\NN`, `\NNN` up to
//! `\377`, and `\uXXXX` with exactly four hex digits. Digits of an octal or
//! unicode escape run until the digit limit, whitespace, a comma, a macro
//! character, or the end of the source; any other character there is an
//! invalid digit. A diagnostic spans the escape from its backslash through the
//! character that made it invalid.
//!
//! Native strings are UTF-8, so a `\uXXXX` escape that names a UTF-16
//! surrogate must pair a high surrogate with an immediately following low
//! one; the pair becomes the supplementary code point it encodes, which is
//! the same text Clojure builds. An isolated surrogate, which the JVM keeps as
//! a lone UTF-16 unit, is E0008 instead (preserving such units is #73).

use crate::{trivia, Reader};
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};

/// One decoded escape or source character of a string literal.
enum Unit {
    /// A Unicode scalar value.
    Scalar(char),
    /// A UTF-16 surrogate named by `\uXXXX`, with the span of its escape.
    Surrogate(u32, Span),
}

/// Accumulates the text of a string literal and pairs surrogate escapes.
#[derive(Default)]
struct StringText {
    text: String,
    /// A high surrogate waiting for its low half, with its escape span.
    high: Option<(u32, Span)>,
}

/// The digit grammar of a numeric escape.
#[derive(Clone, Copy)]
struct EscapeDigits {
    radix: u32,
    max_len: usize,
}

/// Octal escape `\ooo`: at most three digits.
const OCTAL: EscapeDigits = EscapeDigits {
    radix: 8,
    max_len: 3,
};
/// Unicode escape `\uXXXX`: hex digits, at most four.
const UNICODE: EscapeDigits = EscapeDigits {
    radix: 16,
    max_len: 4,
};

impl Reader<'_> {
    /// Reads the string literal whose opening quote is at `start`.
    ///
    /// # Errors
    ///
    /// E0007 when the source ends before the closing quote; E0008 for an
    /// invalid or isolated-surrogate `\u` escape; E0009 for an unknown or
    /// out-of-range escape.
    pub(super) fn read_string(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // Opening quote.
        let mut text = StringText::default();
        loop {
            let unit = match self.bump() {
                None => return Err(self.unterminated_string(start)),
                Some('"') => break,
                Some('\\') => self.read_string_escape(start)?,
                Some(c) => Unit::Scalar(c),
            };
            text.push(unit).map_err(|span| self.lone_surrogate(span))?;
        }
        let text = text.finish().map_err(|span| self.lone_surrogate(span))?;
        Ok(Spanned::new(Form::Str(text), self.span_from(start)))
    }

    /// Decodes the escape after a consumed backslash of the string at
    /// `string_start`.
    fn read_string_escape(&mut self, string_start: u32) -> Result<Unit, Diagnostic> {
        // INVARIANT: the backslash is one byte immediately before the cursor.
        let escape_start = self.offset() - 1;
        let Some(c) = self.bump() else {
            return Err(self.unterminated_string(string_start));
        };
        let simple = match c {
            't' => '\t',
            'r' => '\r',
            'n' => '\n',
            '\\' => '\\',
            '"' => '"',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'u' => return self.read_unicode_escape(escape_start),
            d if d.is_ascii_digit() => return self.read_octal_escape(escape_start, d),
            other => {
                let message = format!("sequência de escape desconhecida `\\{other}`");
                return Err(self.err("E0009", message, self.span_from(escape_start)));
            }
        };
        Ok(Unit::Scalar(simple))
    }

    /// Decodes `\N`, `\NN`, or `\NNN` whose first digit `first` is consumed.
    fn read_octal_escape(&mut self, escape_start: u32, first: char) -> Result<Unit, Diagnostic> {
        let value = self
            .read_escape_digits(first, OCTAL)
            .map_err(|bad| self.invalid_escape_digit("E0009", escape_start, bad))?;
        if value > 0o377 {
            return Err(self
                .err(
                    "E0009",
                    "escape octal fora do intervalo `\\0`–`\\377`",
                    self.span_from(escape_start),
                )
                .with_help("um escape octal vai de 0 a 377 (255)"));
        }
        // INVARIANT: values up to 0o377 are Latin-1 scalar values.
        Ok(Unit::Scalar(char::from_u32(value).unwrap_or('\0')))
    }

    /// Decodes `\uXXXX` after its consumed `u`.
    fn read_unicode_escape(&mut self, escape_start: u32) -> Result<Unit, Diagnostic> {
        let first = match self.bump() {
            Some(c) if c.is_ascii_hexdigit() => c,
            other => {
                let shown = other.map(String::from).unwrap_or_default();
                let message = format!("escape unicode inválido `\\u{shown}` (esperado \\uXXXX)");
                return Err(self.err("E0008", message, self.span_from(escape_start)));
            }
        };
        let digits_start = self.offset();
        let value = self
            .read_escape_digits(first, UNICODE)
            .map_err(|bad| self.invalid_escape_digit("E0008", escape_start, bad))?;
        let length = (self.offset() - digits_start) as usize + 1;
        if length != UNICODE.max_len {
            let message = format!("escape unicode com {length} dígitos; esperado \\uXXXX");
            return Err(self.err("E0008", message, self.span_from(escape_start)));
        }
        Ok(match char::from_u32(value) {
            Some(c) => Unit::Scalar(c),
            None => Unit::Surrogate(value, self.span_from(escape_start)),
        })
    }

    /// Accumulates escape digits after the consumed `first` digit.
    ///
    /// Stops before whitespace, a comma, a macro character, or the end of the
    /// source, and after `max_len` digits.
    ///
    /// # Errors
    ///
    /// Returns the first character that is neither a stop nor a digit of the
    /// radix, after consuming it.
    fn read_escape_digits(&mut self, first: char, grammar: EscapeDigits) -> Result<u32, char> {
        let mut value = first.to_digit(grammar.radix).ok_or(first)?;
        for _ in 1..grammar.max_len {
            match self.peek() {
                Some(c) if !ends_escape_digits(c) => {
                    self.bump();
                    value = value * grammar.radix + c.to_digit(grammar.radix).ok_or(c)?;
                }
                _ => break,
            }
        }
        Ok(value)
    }

    /// Reports `bad` as an invalid digit of the escape at `escape_start`.
    fn invalid_escape_digit(&self, code: &'static str, escape_start: u32, bad: char) -> Diagnostic {
        let message = format!("dígito inválido `{bad}` em escape de string");
        self.err(code, message, self.span_from(escape_start))
    }

    /// Reports a string that reaches the end of the source.
    fn unterminated_string(&self, start: u32) -> Diagnostic {
        self.err(
            "E0007",
            "string sem aspas de fechamento",
            self.span_from(start),
        )
    }

    /// Reports an isolated UTF-16 surrogate escape at `span`.
    fn lone_surrogate(&self, span: Span) -> Diagnostic {
        self.err(
            "E0008",
            "surrogate UTF-16 isolado em escape `\\u`: strings nativas são UTF-8",
            span,
        )
        .with_help("escreva um par alto+baixo (`\\uD83D\\uDE00`) ou o próprio caractere")
    }
}

impl StringText {
    /// Appends `unit`, combining a high surrogate with the low one after it.
    ///
    /// # Errors
    ///
    /// The span of an isolated surrogate escape.
    fn push(&mut self, unit: Unit) -> Result<(), Span> {
        match (self.high.take(), unit) {
            (Some((_, span)), Unit::Scalar(_)) => Err(span),
            (None, Unit::Scalar(c)) => {
                self.text.push(c);
                Ok(())
            }
            (None, Unit::Surrogate(high @ 0xd800..=0xdbff, span)) => {
                self.high = Some((high, span));
                Ok(())
            }
            (Some((high, span)), Unit::Surrogate(low @ 0xdc00..=0xdfff, _)) => {
                let scalar = 0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00);
                // INVARIANT: a high/low pair encodes U+10000..=U+10FFFF.
                self.text.push(char::from_u32(scalar).ok_or(span)?);
                Ok(())
            }
            (Some((_, span)), Unit::Surrogate(..)) | (None, Unit::Surrogate(_, span)) => Err(span),
        }
    }

    /// Returns the text, unless a high surrogate is still unpaired.
    fn finish(self) -> Result<String, Span> {
        match self.high {
            Some((_, span)) => Err(span),
            None => Ok(self.text),
        }
    }
}

/// Reports whether `c` ends the digits of an octal or unicode escape:
/// whitespace, a comma, or a `LispReader` macro character.
fn ends_escape_digits(c: char) -> bool {
    trivia::is_separator(c)
        || matches!(
            c,
            '"' | ';'
                | '\''
                | '@'
                | '^'
                | '`'
                | '~'
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '\\'
                | '%'
                | '#'
        )
}

#[cfg(test)]
#[path = "../tests/unit/string_literal/mod.rs"]
mod tests;

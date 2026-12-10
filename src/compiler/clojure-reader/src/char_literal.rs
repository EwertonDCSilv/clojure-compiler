//! Reads character literals with the token rules of Clojure 1.12.5.
//!
//! As in `clojure.lang.LispReader$CharacterReader`, the character after `\`
//! always starts the token, which then runs to whitespace, a comma, or a
//! terminating macro; `'`, `#`, and `%` stay inside it. The whole token must
//! be one of:
//!
//! - a single character, which must be in the Basic Multilingual Plane
//!   because a Clojure char is one UTF-16 unit;
//! - `newline`, `space`, `tab`, `backspace`, `formfeed`, or `return`;
//! - `u` and exactly four hex digits naming a non-surrogate unit;
//! - `o` and one to three octal digits with a value in `0..=0o377`, checked
//!   in the order length, digits, range.
//!
//! Anything else, such as `\00`, `\a#`, or a supplementary character, is
//! E0016 over the whole token, which is consumed so no suffix becomes a
//! separate form.

use crate::{Reader, TokenKind};
use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};

/// Largest number of digits an octal character literal accepts.
const MAX_OCTAL_DIGITS: usize = 3;

impl Reader<'_> {
    /// Reads the character literal whose backslash is at `start`.
    ///
    /// # Errors
    ///
    /// E0015 when the source ends after the backslash; E0016 over the whole
    /// token when it names no Clojure character.
    pub(super) fn read_char(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // Backslash.
        let Some(first) = self.bump() else {
            return Err(self.err("E0015", "`\\` sem caractere", self.span_from(start)));
        };
        let mut token = String::from(first);
        token.push_str(&self.read_token_str(TokenKind::Symbolic));
        let span = self.span_from(start);
        decode_char_token(&token)
            .map(|c| Spanned::new(Form::Char(c), span))
            .map_err(|message| self.err("E0016", message, span))
    }
}

/// Converts the whole token after `\` into its character.
///
/// # Errors
///
/// Returns the Portuguese message for a token that names no Clojure char.
fn decode_char_token(token: &str) -> Result<char, String> {
    let mut chars = token.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return single_char(c);
    }
    if let Some(c) = named_char(token) {
        return Ok(c);
    }
    if let Some(hex) = token.strip_prefix('u') {
        return decode_unicode_char(hex)
            .map_err(|reason| format!("char unicode inválido `\\{token}`: {reason}"));
    }
    if token.starts_with('o') {
        return decode_octal_char(token)
            .map_err(|reason| format!("caractere octal inválido `\\{token}`: {reason}"));
    }
    Err(format!("nome de caractere desconhecido `\\{token}`"))
}

/// Accepts a one-character token unless it lies outside the BMP.
fn single_char(c: char) -> Result<char, String> {
    if u32::from(c) > 0xffff {
        return Err(format!(
            "caractere `\\{c}` fora do BMP: um char do Clojure é uma unidade UTF-16; use uma string"
        ));
    }
    Ok(c)
}

/// Maps the character names `CharacterReader` accepts.
fn named_char(token: &str) -> Option<char> {
    match token {
        "newline" => Some('\n'),
        "space" => Some(' '),
        "tab" => Some('\t'),
        "backspace" => Some('\u{8}'),
        "formfeed" => Some('\u{c}'),
        "return" => Some('\r'),
        _ => None,
    }
}

/// Converts the four hex digits after `\u`, rejecting surrogate units.
///
/// # Errors
///
/// Returns a Portuguese reason for a digit count other than four, a non-hex
/// digit, or a UTF-16 surrogate, in that order of precedence.
fn decode_unicode_char(hex: &str) -> Result<char, String> {
    let count = hex.chars().count();
    if count != 4 {
        return Err(format!("{count} dígitos; esperados 4"));
    }
    let mut value = 0u32;
    for digit in hex.chars() {
        let Some(digit_value) = digit.to_digit(16) else {
            return Err(format!("dígito hexadecimal inválido `{digit}`"));
        };
        value = value * 16 + digit_value;
    }
    // Four hex digits name a BMP unit, so only surrogates fail to convert.
    char::from_u32(value).ok_or_else(|| "surrogate UTF-16 não é um caractere".to_string())
}

/// Converts an `oNNN` word into its character.
///
/// The leading `o` is skipped; every remaining scalar must be an octal digit.
/// The value always fits in Latin-1 because the range check precedes the
/// conversion.
///
/// # Errors
///
/// Returns a Portuguese reason for more than three digits, a non-octal digit,
/// or a value above `0o377`, in that order of precedence.
fn decode_octal_char(word: &str) -> Result<char, String> {
    let digits = word.chars().skip(1).collect::<Vec<_>>();
    if digits.len() > MAX_OCTAL_DIGITS {
        return Err(format!(
            "{} dígitos; o máximo é {MAX_OCTAL_DIGITS}",
            digits.len()
        ));
    }
    let mut value = 0u32;
    for digit in digits {
        let Some(digit_value) = digit.to_digit(8) else {
            return Err(format!("dígito octal inválido `{digit}`"));
        };
        value = value * 8 + digit_value;
    }
    u8::try_from(value)
        .map(char::from)
        .map_err(|_| "o valor deve estar na faixa [0, 377]".to_string())
}

#[cfg(test)]
#[path = "../tests/unit/char_literal/mod.rs"]
mod tests;

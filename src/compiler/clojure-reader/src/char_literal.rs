//! Decodes the octal form `\oNNN` of character literals.
//!
//! `read_char` collects the word after `\` and delegates words that start with
//! `o` and have more characters here. The rules follow Clojure 1.12.5
//! `LispReader.CharacterReader`: one to three octal digits with a value in
//! `0..=0o377`, checked in the order length, digits, range. A lone `\o` is the
//! character `o` and never reaches this module.

use crate::Reader;
use clojure_diagnostics::Diagnostic;

/// Largest number of digits an octal character literal accepts.
const MAX_OCTAL_DIGITS: usize = 3;

impl Reader<'_> {
    /// Decodes the octal word `oNNN`, reporting E0016 over the whole token.
    ///
    /// # Errors
    ///
    /// Returns E0016 when [`decode_octal_char`] rejects the digits.
    pub(super) fn octal_char(&self, word: &str, start: u32) -> Result<char, Diagnostic> {
        decode_octal_char(word).map_err(|reason| {
            self.err(
                "E0016",
                format!("caractere octal inválido `\\{word}`: {reason}"),
                self.span_from(start),
            )
        })
    }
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

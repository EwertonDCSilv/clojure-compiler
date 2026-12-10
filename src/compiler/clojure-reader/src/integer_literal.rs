//! Reads Clojure integer literals written with a radix: hexadecimal `0x2a`,
//! octal `052`, and explicit radix `2r101010` through `36rZ`.
//!
//! The grammar follows Clojure 1.12.5 `LispReader.intPat` after an optional
//! sign: `0x` or `0X` and hexadecimal digits, `0` and octal digits, or a radix
//! of one or two digits without a leading zero, `r` or `R`, and digits in that
//! radix, in either case. Hexadecimal and octal accept the BigInt suffix `N`;
//! in an explicit radix `N` is a digit, so `36rZN` is 1283. A leading zero
//! before any other decimal digit, as in `08`, is invalid. Decimal integers
//! and `0` keep the decimal path of the reader.
//!
//! Values are `i64`. Clojure reads a larger value as a BigInt; this reader
//! rejects it instead of approximating it (`literal.bigint`, #14).

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use std::ops::RangeInclusive;

/// The radixes an explicit `NrDIGITS` literal may name.
const RADIXES: RangeInclusive<u32> = 2..=36;

/// Why a token written in a radix form has no `i64` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RadixError {
    /// A leading zero before a digit that is not octal, as in `08`.
    LeadingZero,
    /// An explicit radix outside 2 through 36, as in `37r1`.
    RadixOutOfRange(u32),
    /// A digit the radix does not allow, as `2` in `2r102`.
    InvalidDigit(char, u32),
    /// A value outside `i64`, which Clojure reads as a BigInt.
    OutOfRange,
    /// The BigInt suffix `N` after hexadecimal or octal digits.
    BigIntSuffix,
}

/// The sign written before an integer literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sign {
    Positive,
    Negative,
}

impl Sign {
    /// Splits one leading `+` or `-` from `tok`.
    fn split(tok: &str) -> (Self, &str) {
        match tok.strip_prefix('-') {
            Some(body) => (Self::Negative, body),
            None => (Self::Positive, tok.strip_prefix('+').unwrap_or(tok)),
        }
    }

    /// Applies the sign to a magnitude.
    fn apply(self, magnitude: i128) -> i128 {
        match self {
            Self::Positive => magnitude,
            Self::Negative => -magnitude,
        }
    }
}

/// The digits of a radix literal, before validation and range checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RadixDigits<'a> {
    /// 16, 8, or the radix written before `r`, which may be out of range.
    radix: u32,
    /// The digits after the prefix, without a BigInt suffix.
    digits: &'a str,
    /// Whether the BigInt suffix `N` follows hexadecimal or octal digits.
    big_int_suffix: bool,
}

impl RadixDigits<'_> {
    /// Converts the digits to an `i64`, rejecting what Clojure reads as a
    /// BigInt.
    ///
    /// Every digit is checked before the value is computed, so an invalid
    /// digit is reported before an overflow, as `java.math.BigInteger` does.
    fn value(self, sign: Sign) -> Result<i64, RadixError> {
        if !RADIXES.contains(&self.radix) {
            return Err(RadixError::RadixOutOfRange(self.radix));
        }
        // INVARIANT: `self.radix` is in `RADIXES`, so `to_digit` cannot panic.
        let digit_values = self
            .digits
            .chars()
            .map(|c| {
                c.to_digit(self.radix)
                    .ok_or(RadixError::InvalidDigit(c, self.radix))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if self.big_int_suffix {
            return Err(RadixError::BigIntSuffix);
        }
        let magnitude = digit_values
            .into_iter()
            .try_fold(0u64, |value, digit| {
                value
                    .checked_mul(u64::from(self.radix))?
                    .checked_add(u64::from(digit))
            })
            .ok_or(RadixError::OutOfRange)?;
        i64::try_from(sign.apply(i128::from(magnitude))).map_err(|_| RadixError::OutOfRange)
    }
}

impl Reader<'_> {
    /// Reads `tok` as a hexadecimal, octal, or explicit-radix integer.
    ///
    /// Returns `None` when `tok` is not written in one of those forms, so the
    /// caller reads it as a decimal integer, a float, or an invalid number.
    ///
    /// # Errors
    ///
    /// The inner result is E0022 over `span` for a leading zero before a
    /// non-octal digit, a radix outside 2 through 36, or a digit outside the
    /// radix, and E0021 for a value outside `i64` or a BigInt suffix.
    pub(super) fn radix_integer(&self, tok: &str, span: Span) -> Option<Result<i64, Diagnostic>> {
        let value = parse_radix_integer(tok)?;
        Some(value.map_err(|error| self.radix_error(tok, error, span)))
    }

    /// Builds the diagnostic for a radix literal without an `i64` value.
    fn radix_error(&self, tok: &str, error: RadixError, span: Span) -> Diagnostic {
        match error {
            RadixError::LeadingZero => self
                .err("E0022", format!("número inválido: `{tok}`"), span)
                .with_help("um zero à esquerda indica um inteiro octal, com dígitos de 0 a 7"),
            RadixError::RadixOutOfRange(radix) => self.err(
                "E0022",
                format!("base {radix} fora da faixa [2, 36] em `{tok}`"),
                span,
            ),
            RadixError::InvalidDigit(digit, radix) => self.err(
                "E0022",
                format!("dígito `{digit}` inválido na base {radix} em `{tok}`"),
                span,
            ),
            RadixError::OutOfRange => self
                .err(
                    "E0021",
                    format!("inteiro fora da faixa de 64 bits: `{tok}`"),
                    span,
                )
                .with_help("BigInt não é suportado no MVP; ver specs/LANGUAGE_SCOPE.md"),
            RadixError::BigIntSuffix => self
                .err(
                    "E0021",
                    format!("BigInt/BigDecimal não suportados no MVP: `{tok}`"),
                    span,
                )
                .with_help("remova o sufixo N/M; ver specs/LANGUAGE_SCOPE.md"),
        }
    }
}

/// Parses `tok` when it is written in a radix form of `intPat`.
///
/// Returns `None` for every other token, including decimal integers and `0`.
fn parse_radix_integer(tok: &str) -> Option<Result<i64, RadixError>> {
    let (sign, body) = Sign::split(tok);
    let digits = match_radix_digits(body)?;
    Some(digits.and_then(|digits| digits.value(sign)))
}

/// Matches an unsigned token body against the radix alternatives of `intPat`.
fn match_radix_digits(body: &str) -> Option<Result<RadixDigits<'_>, RadixError>> {
    if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        return match_suffixed_digits(hex, 16).map(Ok);
    }
    if let Some(after_zero) = body.strip_prefix('0') {
        return match_octal(after_zero);
    }
    match_explicit_radix(body).map(Ok)
}

/// Matches the octal digits after a leading zero, or reports the decimal
/// digit that makes the leading zero invalid.
fn match_octal(after_zero: &str) -> Option<Result<RadixDigits<'_>, RadixError>> {
    if let Some(octal) = match_suffixed_digits(after_zero, 8) {
        return Some(Ok(octal));
    }
    match_suffixed_digits(after_zero, 10).map(|_| Err(RadixError::LeadingZero))
}

/// Matches one or more digits of `radix` with an optional BigInt suffix `N`.
fn match_suffixed_digits(text: &str, radix: u32) -> Option<RadixDigits<'_>> {
    let (digits, big_int_suffix) = match text.strip_suffix('N') {
        Some(digits) => (digits, true),
        None => (text, false),
    };
    let matches = !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix));
    matches.then_some(RadixDigits {
        radix,
        digits,
        big_int_suffix,
    })
}

/// Matches `NrDIGITS`: a radix of one or two digits without a leading zero,
/// `r` or `R`, and ASCII letters or digits.
///
/// `N` stays a digit: the digit group of `intPat` is greedy, so `36rZN` is
/// 1283 and `2r101N` has an invalid digit. The radix is not range-checked
/// here, so `37r1` is matched and later rejected.
fn match_explicit_radix(body: &str) -> Option<RadixDigits<'_>> {
    let (radix, digits) = body.split_once(['r', 'R'])?;
    let radix_matches = matches!(radix.len(), 1 | 2)
        && !radix.starts_with('0')
        && radix.chars().all(|c| c.is_ascii_digit());
    let digits_match = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_alphanumeric());
    if !(radix_matches && digits_match) {
        return None;
    }
    Some(RadixDigits {
        radix: radix.parse().ok()?,
        digits,
        big_int_suffix: false,
    })
}

#[cfg(test)]
#[path = "../tests/unit/integer_literal/mod.rs"]
mod tests;

//! Reads Clojure ratio literals such as `22/7` (#16).
//!
//! Clojure 1.12.5 `LispReader.ratioPat` is `([-+]?[0-9]+)/([0-9]+)`: decimal
//! digits only, a sign only on the numerator, leading zeros allowed and no
//! suffix. The JVM divides while reading, so `1/0` fails with "Divide by
//! zero"; this reader reports E0020 instead. Any other number token with a
//! slash, such as `1/2N` or `1/-2`, is invalid (E0022), as on the JVM.
//!
//! A valid ratio becomes the ratio literal form of
//! [`clojure_syntax::big_number_form`] with the numerator and denominator as
//! canonical decimal text: leading zeros dropped and `-` only before a nonzero
//! numerator. The fraction is not reduced here; the compiled-core constructor
//! normalizes it, so `4/2` evaluates to the Long `2`, as on the JVM.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{big_number_form, BigNumberKind, Form};

/// The canonical texts of a ratio token's two parts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RatioParts {
    /// The signed numerator, without leading zeros.
    numerator: String,
    /// The denominator, without leading zeros; `"0"` when zero.
    denominator: String,
}

/// Why a token with a slash is not a ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RatioError {
    /// The token does not match `ratioPat`.
    Malformed,
    /// The denominator is zero.
    ZeroDenominator,
}

/// `digits` without leading zeros, or `"0"` for an all-zero run.
fn without_leading_zeros(digits: &str) -> &str {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        "0"
    } else {
        trimmed
    }
}

/// Whether `digits` is one or more ASCII decimal digits.
fn all_digits(digits: &str) -> bool {
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Parses `tok` against `ratioPat` into canonical parts.
fn parse_ratio(tok: &str) -> Result<RatioParts, RatioError> {
    let (numerator, denominator) = tok.split_once('/').ok_or(RatioError::Malformed)?;
    let (negative, magnitude) = match numerator.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, numerator.strip_prefix('+').unwrap_or(numerator)),
    };
    if !all_digits(magnitude) || !all_digits(denominator) {
        return Err(RatioError::Malformed);
    }
    let denominator = without_leading_zeros(denominator);
    if denominator == "0" {
        return Err(RatioError::ZeroDenominator);
    }
    let magnitude = without_leading_zeros(magnitude);
    let sign = if negative && magnitude != "0" {
        "-"
    } else {
        ""
    };
    Ok(RatioParts {
        numerator: format!("{sign}{magnitude}"),
        denominator: denominator.to_string(),
    })
}

impl Reader<'_> {
    /// Reads number token `tok`, which contains a slash, as a ratio literal
    /// spanning `span`.
    ///
    /// # Errors
    ///
    /// E0020 over `span` for a zero denominator and E0022 for a token that
    /// does not match `ratioPat`.
    pub(super) fn ratio_literal(&self, tok: &str, span: Span) -> Result<Form, Diagnostic> {
        match parse_ratio(tok) {
            Ok(parts) => {
                let texts = [parts.numerator.as_str(), parts.denominator.as_str()];
                Ok(big_number_form(BigNumberKind::Ratio, &texts, span).node)
            }
            Err(RatioError::ZeroDenominator) => Err(self
                .err(
                    "E0020",
                    format!("denominador zero no literal de razão `{tok}`"),
                    span,
                )
                .with_help("a JVM lança ArithmeticException: Divide by zero ao ler")),
            Err(RatioError::Malformed) => {
                Err(self.err("E0022", format!("número inválido: `{tok}`"), span))
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/ratio_literal/mod.rs"]
mod tests;

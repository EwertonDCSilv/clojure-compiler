//! Matches decimal number tokens against Clojure 1.12.5's number grammar.
//!
//! `clojure.lang.LispReader` accepts a decimal integer as
//! `[-+]?(0|[1-9][0-9]*)N?` and a float as
//! `[-+]?[0-9]+(\.[0-9]*)?([eE][-+]?[0-9]+)?M?`. Radix and octal integers are
//! matched earlier by `integer_literal`. A float token is converted only after
//! it matches the grammar, so the conversion never accepts syntax that only
//! Rust's `f64` parser knows.
//!
//! A decimal integer with the `N` suffix is a BigInt, read by
//! `integer_literal` (#14). An integer or float with the `M` suffix is a
//! BigDecimal (#15), kept as its exact text without the suffix and a leading
//! `+`. Any other `N` or `M` token, such as `1.5N` or `1e1.5M`, is an invalid
//! number, E0022, as on the JVM.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{big_number_form, BigNumberKind, Form};

/// Reports whether `token` is a decimal integer: `[-+]?[0-9]+`.
///
/// Leading zeros are left to the octal rule, which runs first.
fn is_decimal_integer(token: &str) -> bool {
    let digits = strip_sign(token);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Reports whether `token` matches `[-+]?[0-9]+(\.[0-9]*)?([eE][-+]?[0-9]+)?`.
pub(crate) fn is_float_literal(token: &str) -> bool {
    let rest = strip_sign(token);
    let (mantissa, exponent) = match rest.find(['e', 'E']) {
        Some(at) => (&rest[..at], Some(&rest[at + 1..])),
        None => (rest, None),
    };
    let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits_only = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let valid_exponent = exponent.is_none_or(is_decimal_integer);
    !integer.is_empty() && digits_only(integer) && digits_only(fraction) && valid_exponent
}

/// Removes one leading `+` or `-`.
fn strip_sign(token: &str) -> &str {
    token.strip_prefix(['+', '-']).unwrap_or(token)
}

/// The exact text of `token` when it is a BigDecimal literal, an integer or
/// float followed by `M`: the token without the suffix and a leading `+`.
pub(crate) fn bigdecimal_text(token: &str) -> Option<&str> {
    let number = token.strip_suffix('M')?;
    is_float_literal(number).then(|| number.strip_prefix('+').unwrap_or(number))
}

/// The BigDecimal literal form of `token` spanning `span`, or `None` for any
/// other token.
pub(crate) fn bigdecimal_form(token: &str, span: Span) -> Option<Form> {
    let text = bigdecimal_text(token)?;
    Some(big_number_form(BigNumberKind::BigDecimal, &[text], span).node)
}

impl Reader<'_> {
    /// Rejects a token ending in `N` or `M` that is neither a BigInt nor a
    /// BigDecimal, or returns `None` for any other token.
    ///
    /// # Errors
    ///
    /// The returned diagnostic is E0022 over `span`.
    pub(crate) fn arbitrary_precision_suffix(&self, token: &str, span: Span) -> Option<Diagnostic> {
        token
            .ends_with(['N', 'M'])
            .then(|| self.err("E0022", format!("número inválido: `{token}`"), span))
    }
}

#[cfg(test)]
#[path = "../tests/unit/decimal_literal/mod.rs"]
mod tests;

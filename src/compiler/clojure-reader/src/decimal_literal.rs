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
//! `integer_literal` (#14). The `M` (BigDecimal) suffix is E0021 while that
//! type has no literal (#15), but only after a token it may follow: `1.5N` or
//! `1e1.5M` is an invalid number, E0022, as on the JVM.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;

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

impl Reader<'_> {
    /// Classifies a token ending in `N` or `M` that is not a BigInt, or
    /// returns `None` for any other token.
    ///
    /// # Errors
    ///
    /// The returned diagnostic spans `span`: E0021 when `M` follows a number
    /// it may extend, otherwise E0022.
    pub(crate) fn arbitrary_precision_suffix(&self, token: &str, span: Span) -> Option<Diagnostic> {
        let supported = match token.as_bytes().last() {
            Some(b'N') => false,
            Some(b'M') => is_float_literal(&token[..token.len() - 1]),
            _ => return None,
        };
        Some(if supported {
            self.err(
                "E0021",
                format!("literais BigDecimal ainda não são suportados: `{token}`"),
                span,
            )
            .with_help("use (bigdec \"...\"); ver specs/LANGUAGE_SCOPE.md")
        } else {
            self.err("E0022", format!("número inválido: `{token}`"), span)
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/decimal_literal/mod.rs"]
mod tests;

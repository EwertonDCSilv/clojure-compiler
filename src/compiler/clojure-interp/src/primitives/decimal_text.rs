//! The decimal reading of `Double/parseDouble` in the bootstrap interpreter
//! (#1259).
//!
//! The compiled core reads the decimal text of `Double/parseDouble` and
//! `Double/valueOf` through its private `decimal-text-double`, which converts
//! a `java.math.BigDecimal`. The interpreter has no BigDecimal value, so it
//! defines that helper natively, and the on-demand loading of the compiled
//! core (`core_on_demand.rs`) keeps the native one. The native helper accepts
//! the text `new BigDecimal(String)` accepts, an optional sign, digits with an
//! optional point and an optional exponent, and rounds it to the nearest
//! double, as the compiled core does.

use super::install_fn;
use crate::Interp;
use clojure_value::Value;

/// Installs `decimal-text-double`, the compiled core's decimal reader.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "decimal-text-double", |a| match a {
        [Value::Str(text)] => Ok(decimal_text_double(text).map_or(Value::Nil, Value::Float)),
        _ => Err("decimal-text-double requer uma string".into()),
    });
}

/// The nearest double of decimal text `text`, or None when it is not the
/// text of `new BigDecimal(String)`.
fn decimal_text_double(text: &str) -> Option<f64> {
    if is_decimal_text(text) {
        text.parse().ok()
    } else {
        None
    }
}

/// Whether `text` is an optionally signed significand of digits with at most
/// one point and at least one digit, followed by an optional exponent of an
/// `e` or `E`, an optional sign and at least one digit.
fn is_decimal_text(text: &str) -> bool {
    let (significand, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    let digits = unsigned(significand);
    let points = digits.matches('.').count();
    let significand_ok = points <= 1
        && digits.chars().any(|c| c.is_ascii_digit())
        && digits.chars().all(|c| c.is_ascii_digit() || c == '.');
    let exponent_ok = exponent.is_none_or(|e| {
        let e = unsigned(e);
        !e.is_empty() && e.chars().all(|c| c.is_ascii_digit())
    });
    significand_ok && exponent_ok
}

/// `text` without one leading `+` or `-`.
fn unsigned(text: &str) -> &str {
    text.strip_prefix(['+', '-']).unwrap_or(text)
}

#[cfg(test)]
#[path = "../../tests/unit/decimal_text/mod.rs"]
mod tests;

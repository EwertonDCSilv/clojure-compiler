//! Renders finite `f64` values as `java.lang.Double.toString` does on JDK 19+.
//!
//! Clojure prints doubles through `Double.toString`, so printed reader forms
//! match the JVM only with the same digits and layout. The digits form the
//! shortest decimal (two digits at least) that rounds back to the value; when
//! several decimals of that length do, the JDK picks the one closest to the
//! value, breaking an exact tie toward an even last digit. Values with
//! magnitude in `[1e-3, 1e7)` use plain
//! notation (`1234567.0`, `0.001`); the others use computerized scientific
//! notation (`1.0E10`, `4.9E-324`). Every result has at least one fraction
//! digit and no other trailing zero.
//!
//! Non-finite values are the caller's concern: forms print them as `##Inf`,
//! `##-Inf`, and `##NaN`.

/// Significant decimal digits and the exponent of the first one, so the value
/// is `0.d1d2… × 10^(exponent + 1)`, or `d1.d2… × 10^exponent`.
#[derive(Debug, PartialEq, Eq)]
struct Decimal {
    /// Significant digits without leading or trailing zeros (except `"0"`).
    digits: String,
    /// The power of ten of the first digit.
    exponent: i32,
}

/// Returns the `Double.toString` text of the finite value `x`.
///
/// The sign of negative zero is kept: `-0.0` renders as `"-0.0"`.
pub(crate) fn java_double_text(x: f64) -> String {
    let sign = if x.is_sign_negative() { "-" } else { "" };
    let decimal = shortest_decimal(x.abs());
    let body = if (-3..7).contains(&decimal.exponent) {
        plain_text(&decimal)
    } else {
        scientific_text(&decimal)
    };
    format!("{sign}{body}")
}

/// Finds the decimal `Double.toString` prints for the non-negative finite `x`.
fn shortest_decimal(x: f64) -> Decimal {
    if x == 0.0 {
        return Decimal {
            digits: "0".into(),
            exponent: 0,
        };
    }
    let shortest = parse_exponential(&format!("{x:e}"));
    // Among the decimals of that length (two for a one-digit result) that
    // round to `x`, the JDK picks the one closest to `x`, with an even last
    // digit on a tie. A precision format rounds the exact value of `x` half
    // to even, so it yields that decimal whenever it round-trips; Rust's
    // shortest form instead rounds an exact tie up.
    let precision = shortest.digits.len().max(2) - 1;
    let closest = format!("{x:.precision$e}");
    if closest.parse::<f64>() == Ok(x) {
        return parse_exponential(&closest);
    }
    shortest
}

/// Splits Rust's `d.ddde±n` text into trimmed digits and exponent.
fn parse_exponential(text: &str) -> Decimal {
    let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let trimmed = digits.trim_end_matches('0');
    Decimal {
        digits: if trimmed.is_empty() {
            "0".into()
        } else {
            trimmed.into()
        },
        exponent: exponent.parse().unwrap_or(0),
    }
}

/// Formats `decimal` without an exponent, for exponents in `-3..7`.
fn plain_text(decimal: &Decimal) -> String {
    let digits = decimal.digits.as_str();
    if decimal.exponent < 0 {
        let zeros = "0".repeat((-decimal.exponent - 1) as usize);
        return format!("0.{zeros}{digits}");
    }
    let integer_len = decimal.exponent as usize + 1;
    if digits.len() <= integer_len {
        let zeros = "0".repeat(integer_len - digits.len());
        return format!("{digits}{zeros}.0");
    }
    let (integer, fraction) = digits.split_at(integer_len);
    format!("{integer}.{fraction}")
}

/// Formats `decimal` as `d.dddE±n`, with at least one fraction digit.
fn scientific_text(decimal: &Decimal) -> String {
    let (first, rest) = decimal.digits.split_at(1);
    let fraction = if rest.is_empty() { "0" } else { rest };
    format!("{first}.{fraction}E{}", decimal.exponent)
}

#[cfg(test)]
#[path = "../tests/unit/double_text/mod.rs"]
mod tests;

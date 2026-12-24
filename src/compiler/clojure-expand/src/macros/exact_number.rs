//! Exact values of ratio, BigInt and BigDecimal `case` constants (#1251).
//!
//! The reader writes `1/2`, `1N` and `1.5M` as calls of reserved
//! constructors over their exact texts ([`BigNumber`]). The JVM `case` macro
//! sees the numbers those literals read as, so this module turns a literal
//! into its value and gives what the table needs from it:
//!
//! - the normalized constant the JVM prints: `2/4` reads as `1/2`, `4/2` as
//!   `2`, and `1e3M` prints as `1E+3M`, `BigDecimal.toString`;
//! - its `hashCode`: `BigInt.hashCode` (the `Long` hash when the value fits
//!   in a long), `Ratio.hashCode` (the numerator's and the denominator's
//!   `BigInteger.hashCode` combined with `^`) and `BigDecimal.hashCode`
//!   (`31 * unscaled.hashCode() + scale`);
//! - the key under which two constants are `=`, which the JVM rejects as a
//!   duplicate.
//!
//! Values are held in `i128`. A literal beyond it yields `None`, and the
//! caller keeps the literal and its linear expansion.

use clojure_span::{Span, Spanned};
use clojure_syntax::{big_number_form, BigNumber, BigNumberKind, Form, SForm};

/// The value of an arbitrary-precision literal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exact {
    /// A `clojure.lang.BigInt`, or the integer a ratio reduces to. `long`
    /// says whether the reader yields a `Long` rather than a `BigInt`.
    Integer {
        /// The value.
        value: i128,
        /// Whether the reader yields a `java.lang.Long`.
        long: bool,
    },
    /// A reduced `clojure.lang.Ratio`, the sign on the numerator.
    Ratio {
        /// The numerator.
        numerator: i128,
        /// The denominator, greater than 1.
        denominator: i128,
    },
    /// A `java.math.BigDecimal`: `unscaled * 10^-scale`.
    Decimal {
        /// The unscaled value.
        unscaled: i128,
        /// The scale.
        scale: i32,
    },
}

impl Exact {
    /// The value of the literal `form`, or `None` for another form, a zero
    /// denominator, or a value beyond `i128`.
    pub fn of(form: &Form) -> Option<Self> {
        let literal = BigNumber::of(form.strip_meta())?;
        match literal.kind {
            BigNumberKind::BigInt => Some(Exact::Integer {
                value: parse_integer(literal.text)?,
                long: false,
            }),
            BigNumberKind::Ratio => ratio(literal.text, literal.denominator?),
            BigNumberKind::BigDecimal => {
                let (unscaled, scale) = parse_decimal(literal.text)?;
                Some(Exact::Decimal { unscaled, scale })
            }
        }
    }

    /// The form the JVM prints for this value, spanning `span`: a long
    /// integer as an integer literal, the others as their literals.
    pub fn form(&self, span: Span) -> SForm {
        match *self {
            Exact::Integer { value, long: true } => match i64::try_from(value) {
                Ok(long) => Spanned::new(Form::Int(long), span),
                Err(_) => big_number_form(BigNumberKind::BigInt, &[&value.to_string()], span),
            },
            Exact::Integer { value, .. } => {
                big_number_form(BigNumberKind::BigInt, &[&value.to_string()], span)
            }
            Exact::Ratio {
                numerator,
                denominator,
            } => big_number_form(
                BigNumberKind::Ratio,
                &[&numerator.to_string(), &denominator.to_string()],
                span,
            ),
            Exact::Decimal { unscaled, scale } => big_number_form(
                BigNumberKind::BigDecimal,
                &[&decimal_text(unscaled, scale)],
                span,
            ),
        }
    }

    /// `Object.hashCode` of the value on the JVM.
    pub fn hash_code(&self) -> i32 {
        match *self {
            Exact::Integer { value, .. } => match i64::try_from(value) {
                Ok(long) => super::jvm_hash::long_hash_code(long),
                Err(_) => big_integer_hash(value),
            },
            Exact::Ratio {
                numerator,
                denominator,
            } => big_integer_hash(numerator) ^ big_integer_hash(denominator),
            Exact::Decimal { unscaled, scale } => big_integer_hash(unscaled)
                .wrapping_mul(31)
                .wrapping_add(scale),
        }
    }

    /// A text equal for two values that are `=`: integers by value, and
    /// BigDecimals by value whatever their scale, as `compareTo` decides.
    pub fn equality_key(&self) -> String {
        match *self {
            Exact::Integer { value, .. } => format!("integer {value}"),
            Exact::Ratio {
                numerator,
                denominator,
            } => format!("ratio {numerator}/{denominator}"),
            Exact::Decimal { unscaled, scale } => {
                let (unscaled, scale) = strip_zeros(unscaled, scale);
                format!("decimal {unscaled}e{scale}")
            }
        }
    }
}

/// The reduced ratio `numerator/denominator`, or the integer it reduces to.
/// The reader yields a `Long` for such an integer when both texts fit in a
/// long, as `Numbers.divide` over longs does.
fn ratio(numerator: &str, denominator: &str) -> Option<Exact> {
    let (n, d) = (parse_integer(numerator)?, parse_integer(denominator)?);
    if d == 0 {
        return None;
    }
    let long = i64::try_from(n).is_ok() && i64::try_from(d).is_ok();
    // INVARIANT: `d` is not 0, so the divisor is not 0 either.
    let divisor = gcd(n, d) * d.signum();
    let (reduced_n, reduced_d) = (n / divisor, d / divisor);
    if reduced_d == 1 {
        return Some(Exact::Integer {
            value: reduced_n,
            long,
        });
    }
    Some(Exact::Ratio {
        numerator: reduced_n,
        denominator: reduced_d,
    })
}

/// The greatest common divisor of `a` and `b`, positive when either is not 0.
fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// The integer `text`, optionally signed, or `None` beyond `i128`.
fn parse_integer(text: &str) -> Option<i128> {
    text.parse().ok()
}

/// The unscaled value and scale of the decimal token `text`, such as
/// `-1.50`, `1e3` or `2.5E-4`, as `new BigDecimal(text)` reads it.
fn parse_decimal(text: &str) -> Option<(i128, i32)> {
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], text[at + 1..].parse::<i32>().ok()?),
        None => (text, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let fraction_len = i32::try_from(fraction.len()).ok()?;
    Some((parse_integer(&digits)?, fraction_len.checked_sub(exponent)?))
}

/// `unscaled` and `scale` without the trailing zeros of the unscaled value,
/// `BigDecimal.stripTrailingZeros`; zero has scale 0.
fn strip_zeros(mut unscaled: i128, mut scale: i32) -> (i128, i32) {
    if unscaled == 0 {
        return (0, 0);
    }
    while unscaled % 10 == 0 {
        unscaled /= 10;
        scale -= 1;
    }
    (unscaled, scale)
}

/// `BigDecimal.toString` of `unscaled * 10^-scale`, without the `M`: plain
/// notation when the scale is not negative and the adjusted exponent is at
/// least -6, otherwise one digit, the fraction and `E` with a signed exponent.
fn decimal_text(unscaled: i128, scale: i32) -> String {
    let sign = if unscaled < 0 { "-" } else { "" };
    let digits = unscaled.unsigned_abs().to_string();
    // INVARIANT: an i128 has at most 39 digits, so the length fits an i64.
    let length = digits.len() as i64;
    let adjusted = -i64::from(scale) + (length - 1);
    if scale >= 0 && adjusted >= -6 {
        return format!("{sign}{}", plain(&digits, scale as usize));
    }
    let (first, rest) = digits.split_at(1);
    let fraction = if rest.is_empty() {
        String::new()
    } else {
        format!(".{rest}")
    };
    let exponent_sign = if adjusted >= 0 { "+" } else { "" };
    format!("{sign}{first}{fraction}E{exponent_sign}{adjusted}")
}

/// `digits` with a decimal point `scale` places from the right, padded with
/// leading zeros as `0.00ddd` when it has fewer digits than `scale`.
fn plain(digits: &str, scale: usize) -> String {
    if scale == 0 {
        return digits.to_string();
    }
    if digits.len() > scale {
        let (whole, fraction) = digits.split_at(digits.len() - scale);
        return format!("{whole}.{fraction}");
    }
    format!("0.{}{digits}", "0".repeat(scale - digits.len()))
}

/// `BigInteger.hashCode`: `31 * h + word` over the magnitude's 32-bit words,
/// most significant first and without leading zero words, times the sign.
fn big_integer_hash(value: i128) -> i32 {
    let magnitude = value.unsigned_abs();
    let hash = (0..4)
        .rev()
        .map(|word| (magnitude >> (32 * word)) as u32)
        .skip_while(|&word| word == 0)
        .fold(0u32, |h, word| h.wrapping_mul(31).wrapping_add(word));
    (hash as i32).wrapping_mul(value.signum() as i32)
}

#[cfg(test)]
#[path = "../../tests/unit/macros/exact_number/mod.rs"]
mod tests;

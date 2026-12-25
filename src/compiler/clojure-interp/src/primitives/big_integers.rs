//! The runtime's integer text primitives (`runtime/25_bigint.c`), which the
//! compiled core's `bigint`, `biginteger` and BigInteger members call (#1359).
//!
//! `__cljn-bigint-parse` reads an integer in a radix as a BigInt, or as a
//! `java.math.BigInteger` host object boxing it when its third argument is
//! truthy; `__cljn-integer-to-string` writes one in a radix without the `N`
//! of a BigInt. The interpreter's BigInts have 128 bits: a text beyond them
//! fails with an interpreter error where the runtime is unbounded.
//!
//! INVARIANT: the accepted grammar matches `cljn_bigint_parse`: an optional
//! `+` or `-`, then one or more ASCII digits of the radix.

use super::install_fn;
use super::numbers::{as_num, Num};
use crate::Interp;
use clojure_value::{HostObject, Value};
use std::num::IntErrorKind;
use std::rc::Rc;

/// The radix a `toString` outside 2..36 falls back to, as on the JVM.
const DEFAULT_RADIX: u32 = 10;

/// Installs `__cljn-bigint-parse` and `__cljn-integer-to-string`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-bigint-parse", |args| match args {
        [Value::Str(text), Value::Int(radix), java] => parse(text, *radix, java.is_truthy()),
        _ => Err("__cljn-bigint-parse requer texto, base e flag".to_string()),
    });
    install_fn(it, "__cljn-integer-to-string", |args| match args {
        [n, Value::Int(radix)] => integer_text(n, *radix).map(Value::str),
        _ => Err("__cljn-integer-to-string requer inteiro e base".to_string()),
    });
}

/// The `java.math.BigInteger` of `n`, a host object boxing it.
fn big_integer(n: i128) -> Value {
    let object = HostObject::new("java.math.BigInteger", vec![Value::BigInt(n)]);
    Value::Host(Rc::new(object))
}

/// The integer `text` spells in `radix`, a BigInteger when `java`, or nil
/// for malformed text.
///
/// # Errors
///
/// Fails when `radix` is outside 2..36 or the integer exceeds 128 bits.
fn parse(text: &str, radix: i64, java: bool) -> Result<Value, String> {
    let radix = u32::try_from(radix)
        .ok()
        .filter(|r| (2..=36).contains(r))
        .ok_or_else(|| "__cljn-bigint-parse: base fora de 2..36".to_string())?;
    match i128::from_str_radix(text, radix) {
        Ok(n) if java => Ok(big_integer(n)),
        Ok(n) => Ok(Value::BigInt(n)),
        Err(e)
            if matches!(
                e.kind(),
                IntErrorKind::PosOverflow | IntErrorKind::NegOverflow
            ) =>
        {
            Err(format!(
                "__cljn-bigint-parse: inteiro além de 128 bits: {text}"
            ))
        }
        Err(_) => Ok(Value::Nil),
    }
}

/// The lowercase text of integer `n` in `radix`, radix 10 outside 2..36.
///
/// # Errors
///
/// Fails when `n` is not an integer.
fn integer_text(n: &Value, radix: i64) -> Result<String, String> {
    let n = match as_num(n) {
        Ok(Num::I(i)) => i128::from(i),
        Ok(Num::B(b)) => b,
        _ => return Err("__cljn-integer-to-string: argumento não inteiro".to_string()),
    };
    let radix = u32::try_from(radix)
        .ok()
        .filter(|r| (2..=36).contains(r))
        .unwrap_or(DEFAULT_RADIX);
    Ok(radix_text(n, radix))
}

/// The digits of `n` in `radix` (2..36), with a leading `-` when negative.
fn radix_text(n: i128, radix: u32) -> String {
    let mut magnitude = n.unsigned_abs();
    let mut digits = Vec::new();
    loop {
        let digit = (magnitude % u128::from(radix)) as u32;
        // INVARIANT: digit < radix <= 36, so from_digit succeeds.
        digits.push(char::from_digit(digit, radix).unwrap_or('0'));
        magnitude /= u128::from(radix);
        if magnitude == 0 {
            break;
        }
    }
    if n < 0 {
        digits.push('-');
    }
    digits.iter().rev().collect()
}

#[cfg(test)]
#[path = "../../tests/unit/big_integers/mod.rs"]
mod tests;

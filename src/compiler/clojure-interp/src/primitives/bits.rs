//! Bitwise primitives of the bootstrap `clojure.core` (#995).
//!
//! Build-time macros such as test.check's `longify` compute 64-bit constants
//! with these functions. As on the JVM, every operand must be a long: a BigInt
//! or double operand is an error. Shift distances use their low six bits, as
//! Java's `<<`, `>>`, and `>>>` do.
//!
//! `__cljn-bits` is the runtime's `cljn_bits` (`runtime/81_long_bits.c`),
//! which the compiled core's `Long/bitCount`, `Long/reverse` and the
//! unchecked wrapping arithmetic call with an operation code (#1281).

use super::{install_fn, one};
use crate::Interp;
use clojure_value::Value;

/// Installs the bitwise natives into `it`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "bit-and", |a| fold_bits("bit-and", a, |x, y| x & y));
    install_fn(it, "bit-or", |a| fold_bits("bit-or", a, |x, y| x | y));
    install_fn(it, "bit-xor", |a| fold_bits("bit-xor", a, |x, y| x ^ y));
    install_fn(it, "bit-and-not", |a| {
        fold_bits("bit-and-not", a, |x, y| x & !y)
    });
    install_fn(it, "bit-not", |a| Ok(Value::Int(!long_bits(one(a)?)?)));
    install_binary(it, "bit-shift-left", |x, n| x << (n & 63));
    install_binary(it, "bit-shift-right", |x, n| x >> (n & 63));
    install_binary(it, "unsigned-bit-shift-right", |x, n| {
        ((x as u64) >> (n & 63)) as i64
    });
    install_binary(it, "bit-set", |x, n| x | bit(n));
    install_binary(it, "bit-clear", |x, n| x & !bit(n));
    install_binary(it, "bit-flip", |x, n| x ^ bit(n));
    install_fn(it, "bit-test", |a| {
        let (x, n) = long_pair("bit-test", a)?;
        Ok(Value::Bool(x & bit(n) != 0))
    });
    install_fn(it, "__cljn-bits", runtime_bits);
}

/// `__cljn-bits` operation code of bit-test, the one with a boolean result.
const BITS_TEST: i64 = 8;

/// `(__cljn-bits op x y)`: bit operation `op`, numbered as the runtime's
/// `BITS_*`, on longs `x` and `y`; the unary operations ignore `y`.
fn runtime_bits(a: &[Value]) -> Result<Value, String> {
    let [Value::Int(op), x, y] = a else {
        return Err("operação de bits inválida".to_string());
    };
    let x = long_bits(x)?;
    // BITS_NOT and BITS_BIT_COUNT through BITS_REVERSE take one operand.
    let unary = *op == 4 || (12..=15).contains(op);
    let y = if unary { 0 } else { long_bits(y)? };
    let result = bits_compute(*op, x, y).ok_or("operação de bits desconhecida")?;
    Ok(match *op {
        BITS_TEST => Value::Bool(result != 0),
        _ => Value::Int(result),
    })
}

/// Operation `op` on `x` and `y` as `bits_compute` of the runtime, or
/// `None` for an unknown code.
fn bits_compute(op: i64, x: i64, y: i64) -> Option<i64> {
    let n = (y & 63) as u32;
    Some(match op {
        0 => x & y,                    // BITS_AND
        1 => x | y,                    // BITS_OR
        2 => x ^ y,                    // BITS_XOR
        3 => x & !y,                   // BITS_AND_NOT
        4 => !x,                       // BITS_NOT
        5 => x << n,                   // BITS_SHIFT_LEFT
        6 => x >> n,                   // BITS_SHIFT_RIGHT
        7 => ((x as u64) >> n) as i64, // BITS_UNSIGNED_SHIFT_RIGHT
        BITS_TEST => (x >> n) & 1,
        9 => x | bit(y),                     // BITS_SET
        10 => x & !bit(y),                   // BITS_CLEAR
        11 => x ^ bit(y),                    // BITS_FLIP
        12 => i64::from(x.count_ones()),     // BITS_BIT_COUNT
        13 => i64::from(x.leading_zeros()),  // BITS_LEADING_ZEROS
        14 => i64::from(x.trailing_zeros()), // BITS_TRAILING_ZEROS
        15 => x.reverse_bits(),              // BITS_REVERSE
        16 => x.wrapping_add(y),             // BITS_WRAPPING_ADD
        17 => x.wrapping_sub(y),             // BITS_WRAPPING_SUBTRACT
        18 => x.wrapping_mul(y),             // BITS_WRAPPING_MULTIPLY
        _ => return None,
    })
}

/// Installs `name` as a two-long operation `op`.
fn install_binary(it: &mut Interp, name: &'static str, op: fn(i64, i64) -> i64) {
    install_fn(it, name, move |a| {
        let (x, n) = long_pair(name, a)?;
        Ok(Value::Int(op(x, n)))
    });
}

/// The long with only bit `n & 63` set.
fn bit(n: i64) -> i64 {
    1i64 << (n & 63)
}

/// Folds `op` over at least two long arguments, as the variadic `bit-and`.
fn fold_bits(name: &str, a: &[Value], op: fn(i64, i64) -> i64) -> Result<Value, String> {
    if a.len() < 2 {
        return Err(format!("{name} requer ao menos 2 argumentos"));
    }
    let mut acc = long_bits(&a[0])?;
    for v in &a[1..] {
        acc = op(acc, long_bits(v)?);
    }
    Ok(Value::Int(acc))
}

/// The two long arguments of `name`.
fn long_pair(name: &str, a: &[Value]) -> Result<(i64, i64), String> {
    match a {
        [x, n] => Ok((long_bits(x)?, long_bits(n)?)),
        _ => Err(format!("{name} requer 2 argumentos, recebeu {}", a.len())),
    }
}

/// The bits of long `v`, or of a boxed Byte widened to a long (#1364); any
/// other value is an error, as on the JVM.
fn long_bits(v: &Value) -> Result<i64, String> {
    match v {
        Value::Int(n) => Ok(*n),
        Value::Host(object) if super::numbers::is_byte(v) => match object.boxed_number() {
            Some(Value::Int(n)) => Ok(n),
            _ => Err("operação de bits não suportada para host-object".to_string()),
        },
        other => Err(format!(
            "operação de bits não suportada para {}",
            other.type_name()
        )),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/bits/mod.rs"]
mod tests;

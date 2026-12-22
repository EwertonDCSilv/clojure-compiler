//! Bitwise primitives of the bootstrap `clojure.core` (#995).
//!
//! Build-time macros such as test.check's `longify` compute 64-bit constants
//! with these functions. As on the JVM, every operand must be a long: a BigInt
//! or double operand is an error. Shift distances use their low six bits, as
//! Java's `<<`, `>>`, and `>>>` do.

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

/// The bits of long `v`; any other value is an error, as on the JVM.
fn long_bits(v: &Value) -> Result<i64, String> {
    match v {
        Value::Int(n) => Ok(*n),
        other => Err(format!(
            "operação de bits não suportada para {}",
            other.type_name()
        )),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/bits/mod.rs"]
mod tests;

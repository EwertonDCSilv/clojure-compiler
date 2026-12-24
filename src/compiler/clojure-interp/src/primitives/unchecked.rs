//! The unchecked arithmetic of the bootstrap `clojure.core` (#1200, #1232):
//! `unchecked-add`, `unchecked-subtract`, `unchecked-multiply`,
//! `unchecked-inc`, `unchecked-dec` and `unchecked-negate` wrap two longs in
//! two's complement, as the JVM's, so `(unchecked-inc Long/MAX_VALUE)` is
//! `Long/MIN_VALUE`; with a BigInt or double operand they follow the checked
//! operators of the parent module. `dotimes` steps with `unchecked-inc`.
//! `unchecked-inc-int`, the step of `areduce` (#1251), coerces its argument
//! with `int` and wraps at the `int` range.

use super::{arith, as_num, install_fn, int_of, num_val, one, Arith, Interp, Num, ADD, MUL, SUB};
use clojure_value::Value;

/// Installs the seven unchecked operators.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "unchecked-add", |a| binary(a, &ADD, i64::wrapping_add));
    install_fn(it, "unchecked-subtract", |a| {
        binary(a, &SUB, i64::wrapping_sub)
    });
    install_fn(it, "unchecked-multiply", |a| {
        binary(a, &MUL, i64::wrapping_mul)
    });
    install_fn(it, "unchecked-inc", |a| {
        Ok(num_val(unchecked(
            &ADD,
            i64::wrapping_add,
            as_num(one(a)?)?,
            Num::I(1),
        )?))
    });
    install_fn(it, "unchecked-dec", |a| {
        Ok(num_val(unchecked(
            &SUB,
            i64::wrapping_sub,
            as_num(one(a)?)?,
            Num::I(1),
        )?))
    });
    install_fn(it, "unchecked-inc-int", |a| inc_int(one(a)?));
    install_fn(it, "unchecked-negate", |a| {
        Ok(num_val(unchecked(
            &SUB,
            i64::wrapping_sub,
            Num::I(0),
            as_num(one(a)?)?,
        )?))
    });
}

/// `(unchecked-inc-int v)`: `v` coerced with `int`, plus one, wrapping
/// `Integer/MAX_VALUE` to `Integer/MIN_VALUE`.
///
/// # Errors
///
/// As `int`: a non-number, or a value beyond the `int` range.
fn inc_int(v: &Value) -> Result<Value, String> {
    // INVARIANT: `int_of` returns a value in the `int` range.
    let x = int_of(v)? as i32;
    Ok(Value::Int(i64::from(x.wrapping_add(1))))
}

/// The two-argument operator `op` over `args`, wrapping two longs with `wrap`.
///
/// # Errors
///
/// Fails without exactly two numeric arguments, as the JVM's fixed arity.
fn binary(args: &[Value], op: &Arith, wrap: fn(i64, i64) -> i64) -> Result<Value, String> {
    let [x, y] = args else {
        return Err("esperava 2 argumentos".into());
    };
    Ok(num_val(unchecked(op, wrap, as_num(x)?, as_num(y)?)?))
}

/// `wrap` of two longs, otherwise the checked `op` of [`arith`].
///
/// # Errors
///
/// As [`arith`], for a BigInt result past the 128-bit range.
fn unchecked(op: &Arith, wrap: fn(i64, i64) -> i64, a: Num, b: Num) -> Result<Num, String> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => Ok(Num::I(wrap(x, y))),
        _ => arith(op, a, b),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/unchecked/mod.rs"]
mod tests;

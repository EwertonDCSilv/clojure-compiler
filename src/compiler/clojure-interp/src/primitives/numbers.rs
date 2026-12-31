//! Numeric primitives of the bootstrap `clojure.core`: arithmetic, numeric
//! comparison, and the `long`, `double`, and `num` conversions over the
//! interpreter's longs, BigInts, and doubles.
//!
//! Long arithmetic is checked: overflow is an error rather than a promotion,
//! as with the JVM's `+`. An operation with a BigInt operand yields a BigInt
//! (`(* 3N 4)` is `12N`), and one with a double operand yields a double. BigInts
//! are limited to 128 bits, so overflow past that range is an error too.
//! Integer comparison is exact; it does not round through doubles (#995).
//! An inexact integer division fails, since ratios are unsupported. The
//! promoting `+'`, `-'`, `*'`, `inc'` and `dec'` turn a long overflow into a
//! BigInt instead (#1123), and the `unchecked-` operators wrap it (#1200).

use super::{install_fn, one, two};
use crate::Interp;
use clojure_value::{utf16, Value};
use std::cmp::Ordering;

#[path = "promoting.rs"]
mod promoting;
#[path = "unchecked.rs"]
mod unchecked;

/// Internal numeric classification for mixed long/BigInt/double arithmetic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Num {
    I(i64),
    B(i128),
    F(f64),
}

/// Numeric view of `v`, the integer of a boxed Byte or BigInteger (#1359),
/// or an `esperava número` error.
pub(super) fn as_num(v: &Value) -> Result<Num, String> {
    let not_a_number = || format!("esperava número, recebeu {}", v.type_name());
    match v {
        Value::Int(n) => Ok(Num::I(*n)),
        Value::BigInt(n) => Ok(Num::B(*n)),
        Value::Float(x) => Ok(Num::F(*x)),
        Value::Host(object) => match object.boxed_number() {
            Some(number) => as_num(&number),
            None => Err(not_a_number()),
        },
        _ => Err(not_a_number()),
    }
}

/// Value of a numeric result.
fn num_val(n: Num) -> Value {
    match n {
        Num::I(i) => Value::Int(i),
        Num::B(b) => Value::BigInt(b),
        Num::F(f) => Value::Float(f),
    }
}

/// `n` as a double.
pub(super) fn to_f(n: Num) -> f64 {
    match n {
        Num::I(i) => i as f64,
        Num::B(b) => b as f64,
        Num::F(f) => f,
    }
}

/// `n` as a 128-bit integer, or `None` for a double.
fn wide(n: Num) -> Option<i128> {
    match n {
        Num::I(i) => Some(i128::from(i)),
        Num::B(b) => Some(b),
        Num::F(_) => None,
    }
}

/// One checked binary arithmetic operation, per operand category.
struct Arith {
    /// The operator's name, for the overflow error.
    name: &'static str,
    /// The long operation; `None` on overflow.
    long: fn(i64, i64) -> Option<i64>,
    /// The BigInt operation; `None` past the 128-bit range.
    big: fn(i128, i128) -> Option<i128>,
    /// The double operation.
    float: fn(f64, f64) -> f64,
}

const ADD: Arith = Arith {
    name: "+",
    long: i64::checked_add,
    big: i128::checked_add,
    float: |x, y| x + y,
};
const SUB: Arith = Arith {
    name: "-",
    long: i64::checked_sub,
    big: i128::checked_sub,
    float: |x, y| x - y,
};
const MUL: Arith = Arith {
    name: "*",
    long: i64::checked_mul,
    big: i128::checked_mul,
    float: |x, y| x * y,
};

/// Installs the arithmetic and numeric comparison natives into `it`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "+", |a| fold_arith(a, Num::I(0), add));
    install_fn(it, "*", |a| fold_arith(a, Num::I(1), mul));
    install_fn(it, "-", |a| match a.len() {
        0 => Err("- requer ao menos 1 argumento".into()),
        1 => Ok(num_val(neg(as_num(&a[0])?)?)),
        _ => {
            let mut acc = as_num(&a[0])?;
            for v in &a[1..] {
                acc = sub(acc, as_num(v)?)?;
            }
            Ok(num_val(acc))
        }
    });
    install_fn(it, "/", |a| {
        if a.len() < 2 {
            return Err("/ requer ao menos 2 argumentos".into());
        }
        let mut acc = as_num(&a[0])?;
        for v in &a[1..] {
            acc = div(acc, as_num(v)?)?;
        }
        Ok(num_val(acc))
    });
    install_fn(it, "inc", |a| {
        Ok(num_val(add(as_num(one(a)?)?, Num::I(1))?))
    });
    install_fn(it, "dec", |a| {
        Ok(num_val(sub(as_num(one(a)?)?, Num::I(1))?))
    });
    install_fn(it, "quot", |a| int_binop(a, i128::wrapping_div));
    install_fn(it, "rem", |a| int_binop(a, i128::wrapping_rem));
    install_fn(it, "mod", |a| int_binop(a, clojure_mod));
    promoting::install(it);
    unchecked::install(it);
    install_fn(it, "max", |a| fold_cmp(a, true));
    install_fn(it, "min", |a| fold_cmp(a, false));
    install_fn(it, "abs", |a| match as_num(one(a)?)? {
        Num::I(i) => Ok(Value::Int(i.abs())),
        Num::B(b) => Ok(Value::BigInt(b.abs())),
        Num::F(f) => Ok(Value::Float(f.abs())),
    });
    install_conversions(it);

    install_fn(it, "==", |a| {
        num_chain(a, |o| o == std::cmp::Ordering::Equal)
    });
    install_fn(it, "<", |a| num_chain(a, |o| o == std::cmp::Ordering::Less));
    install_fn(it, ">", |a| {
        num_chain(a, |o| o == std::cmp::Ordering::Greater)
    });
    install_fn(it, "<=", |a| {
        num_chain(a, |o| o != std::cmp::Ordering::Greater)
    });
    install_fn(it, ">=", |a| {
        num_chain(a, |o| o != std::cmp::Ordering::Less)
    });
}

/// Applies `op` to `a` and `b`: a double operand gives a double, a BigInt
/// operand a BigInt, and two longs a long.
///
/// # Errors
///
/// Fails with `overflow em <op>` when the long or 128-bit result overflows.
fn arith(op: &Arith, a: Num, b: Num) -> Result<Num, String> {
    let overflow = || format!("overflow em {}", op.name);
    match (a, b) {
        (Num::I(x), Num::I(y)) => (op.long)(x, y).map(Num::I).ok_or_else(overflow),
        (Num::F(_), _) | (_, Num::F(_)) => Ok(Num::F((op.float)(to_f(a), to_f(b)))),
        _ => match (wide(a), wide(b)) {
            (Some(x), Some(y)) => (op.big)(x, y).map(Num::B).ok_or_else(overflow),
            _ => Ok(Num::F((op.float)(to_f(a), to_f(b)))),
        },
    }
}
/// Sum, by the rules of [`arith`].
fn add(a: Num, b: Num) -> Result<Num, String> {
    arith(&ADD, a, b)
}
/// Difference, by the rules of [`arith`].
fn sub(a: Num, b: Num) -> Result<Num, String> {
    arith(&SUB, a, b)
}
/// Product, by the rules of [`arith`].
fn mul(a: Num, b: Num) -> Result<Num, String> {
    arith(&MUL, a, b)
}
/// Quotient; inexact integer division fails, since ratios are unsupported.
/// A BigInt operand keeps the quotient a BigInt.
fn div(a: Num, b: Num) -> Result<Num, String> {
    let (Some(x), Some(y)) = (wide(a), wide(b)) else {
        return Ok(Num::F(to_f(a) / to_f(b)));
    };
    if y == 0 {
        return Err("divisão por zero".into());
    }
    if x % y != 0 {
        return Err(format!(
            "ratios não são suportados no MVP: {x}/{y} (ver specs/LANGUAGE_SCOPE.md)"
        ));
    }
    let quotient = x.checked_div(y).ok_or("overflow em /")?;
    match (a, b) {
        (Num::I(_), Num::I(_)) => i64::try_from(quotient)
            .map(Num::I)
            .map_err(|_| "overflow em /".into()),
        _ => Ok(Num::B(quotient)),
    }
}
/// Negation; negating the most negative long or BigInt overflows.
fn neg(a: Num) -> Result<Num, String> {
    let overflow = || "overflow em -".to_string();
    match a {
        Num::I(i) => i.checked_neg().map(Num::I).ok_or_else(overflow),
        Num::B(b) => b.checked_neg().map(Num::B).ok_or_else(overflow),
        Num::F(f) => Ok(Num::F(-f)),
    }
}

/// Folds `op` over the arguments from `init`.
fn fold_arith(
    a: &[Value],
    init: Num,
    op: fn(Num, Num) -> Result<Num, String>,
) -> Result<Value, String> {
    let mut acc = init;
    for v in a {
        acc = op(acc, as_num(v)?)?;
    }
    Ok(num_val(acc))
}

/// Applies the integer division `op` to the first two arguments, longs or
/// BigInts, in 128 bits: a BigInt operand gives a BigInt, two longs a long,
/// truncated to 64 bits as Java's `Long.MIN_VALUE / -1` is (#1200).
///
/// # Errors
///
/// Fails for a non-integer operand, and with `divisão por zero` for a zero
/// divisor.
fn int_binop(a: &[Value], op: fn(i128, i128) -> i128) -> Result<Value, String> {
    two(a)?;
    let integer = |v: &Value| match v {
        Value::Int(n) => Some(i128::from(*n)),
        Value::BigInt(n) => Some(*n),
        _ => None,
    };
    let (Some(x), Some(y)) = (integer(&a[0]), integer(&a[1])) else {
        return Err("operação requer inteiros".into());
    };
    if y == 0 {
        return Err("divisão por zero".into());
    }
    let result = op(x, y);
    match (&a[0], &a[1]) {
        (Value::Int(_), Value::Int(_)) => Ok(Value::Int(result as i64)),
        _ => Ok(Value::BigInt(result)),
    }
}

/// Clojure's `mod`: the remainder with the sign of the divisor, so
/// `(mod 7 -2)` is -1 and `(mod -7 2)` is 1.
fn clojure_mod(x: i128, y: i128) -> i128 {
    let m = x.wrapping_rem(y);
    if m == 0 || (x > 0) == (y > 0) {
        m
    } else {
        m + y
    }
}

/// `max` or `min`: compares with [`compare`] and returns the winning operand
/// unchanged. A NaN operand never wins.
fn fold_cmp(a: &[Value], want_max: bool) -> Result<Value, String> {
    if a.is_empty() {
        return Err("min/max requer ao menos 1 argumento".into());
    }
    let wanted = if want_max {
        Ordering::Greater
    } else {
        Ordering::Less
    };
    let mut best = as_num(&a[0])?;
    for v in &a[1..] {
        let n = as_num(v)?;
        if compare(n, best).ok() == Some(wanted) {
            best = n;
        }
    }
    Ok(num_val(best))
}

/// Orders two numbers: exactly when both are integers, as doubles otherwise.
///
/// # Errors
///
/// Fails when a double operand is NaN.
pub(super) fn compare(a: Num, b: Num) -> Result<Ordering, String> {
    match (wide(a), wide(b)) {
        (Some(x), Some(y)) => Ok(x.cmp(&y)),
        _ => to_f(a)
            .partial_cmp(&to_f(b))
            .ok_or_else(|| "comparação com NaN".to_string()),
    }
}

/// Whether `pred` holds for each adjacent pair, ordered by [`compare`]. A
/// pair with a NaN, which [`compare`] cannot order, is false, as every JVM
/// comparison with NaN is (#1259).
fn num_chain(a: &[Value], pred: fn(Ordering) -> bool) -> Result<Value, String> {
    for w in a.windows(2) {
        let ordered = compare(as_num(&w[0])?, as_num(&w[1])?);
        if !ordered.is_ok_and(pred) {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

/// Installs `long`, `unchecked-long` (#1530), `int`, `char` (#1313),
/// `double`, `num`, the BigInt literal constructor, and the `Long` (#995) and
/// `Byte` (#1359) range constants.
fn install_conversions(it: &mut Interp) {
    install_fn(it, "long", |a| long_of(one(a)?).map(Value::Int));
    install_fn(it, "unchecked-long", |a| {
        unchecked_long_of(one(a)?).map(Value::Int)
    });
    install_fn(it, "int", |a| int_of(one(a)?).map(Value::Int));
    install_fn(it, "char", |a| char_of(one(a)?).map(Value::Char));
    install_fn(it, "double", |a| Ok(Value::Float(to_f(as_num(one(a)?)?))));
    // `num` casts to Number, so nil passes through, as on the JVM (#1271).
    install_fn(it, "num", |a| match one(a)? {
        Value::Nil => Ok(Value::Nil),
        x => as_num(x).map(num_val),
    });
    install_fn(it, "__cljn-bigint-literal", |a| match one(a)? {
        Value::Str(text) => bigint_literal(text).map(Value::BigInt),
        other => Err(format!(
            "__cljn-bigint-literal: esperava string, recebeu {}",
            other.type_name()
        )),
    });
    for class in ["Long", "java.lang.Long"] {
        it.define(format!("{class}/MAX_VALUE"), Value::Int(i64::MAX));
        it.define(format!("{class}/MIN_VALUE"), Value::Int(i64::MIN));
    }
    for class in ["Byte", "java.lang.Byte"] {
        it.define(format!("{class}/MAX_VALUE"), boxed_byte(i8::MAX));
        it.define(format!("{class}/MIN_VALUE"), boxed_byte(i8::MIN));
    }
}

/// The class of a boxed Byte.
pub(super) const BYTE_CLASS: &str = "java.lang.Byte";

/// The `java.lang.Byte` of `n`, a host object boxing it (#1359), as
/// `unchecked-byte`, `aget` of a byte array and its items give it (#1364).
pub(super) fn boxed_byte(n: i8) -> Value {
    let object = clojure_value::HostObject::new(BYTE_CLASS, vec![Value::Int(i64::from(n))]);
    Value::Host(std::rc::Rc::new(object))
}

/// Whether `value` is a boxed `java.lang.Byte`.
pub(super) fn is_byte(value: &Value) -> bool {
    matches!(value.unmeta(), Value::Host(object) if object.class == BYTE_CLASS)
}

/// `(unchecked-long v)`, Java's `Number.longValue()` (#1530): a double
/// truncated toward zero and saturated at the long bounds, NaN giving 0, and
/// the low 64 bits of a BigInt.
///
/// # Errors
///
/// Fails when `v` is not a number; the caller throws the JVM's cast.
fn unchecked_long_of(v: &Value) -> Result<i64, String> {
    let n = as_num(v)
        .map_err(|_| format!("unchecked-long: esperava número, recebeu {}", v.type_name()))?;
    // Rust's `as` truncates, saturates and maps NaN to 0, as Java's
    // narrowing does, and keeps an integer's low 64 bits.
    Ok(match n {
        Num::I(i) => i,
        Num::B(b) => b as i64,
        Num::F(f) => f as i64,
    })
}

/// `(long v)`: a long unchanged, a BigInt in the long range, a double
/// truncated toward zero, or a character's code point.
///
/// # Errors
///
/// Fails when `v` is out of the long range or not a number or character.
fn long_of(v: &Value) -> Result<i64, String> {
    // Long.MAX_VALUE rounds to 2^63 as a double, the bound the JVM checks.
    const BOUND: f64 = 9_223_372_036_854_775_808.0;
    let out_of_range = |shown: String| format!("valor fora do intervalo de long: {shown}");
    if let Value::Char(c) = v {
        return Ok(i64::from(utf16::char_code(*c)));
    }
    let n = as_num(v).map_err(|_| format!("long: esperava número, recebeu {}", v.type_name()))?;
    match n {
        Num::I(i) => Ok(i),
        Num::B(b) => i64::try_from(b).map_err(|_| out_of_range(b.to_string())),
        Num::F(f) if f.abs() > BOUND => Err(out_of_range(f.to_string())),
        // Truncation saturates at the bounds and maps NaN to 0, as the JVM does.
        Num::F(f) => Ok(f as i64),
    }
}

/// `(int v)`: [`long_of`] `v`, which must fit a 32-bit int, as on the JVM;
/// the interpreter keeps it as a long.
///
/// # Errors
///
/// Fails when `v` is out of the int range or not a number or character.
fn int_of(v: &Value) -> Result<i64, String> {
    let n = long_of(v)?;
    i32::try_from(n)
        .map(i64::from)
        .map_err(|_| format!("valor fora do intervalo de int: {n}"))
}

/// `(char v)`: a char unchanged, or the char of the UTF-16 code `(long v)`, as
/// `RT.charCast` gives it (#1313).
///
/// # Errors
///
/// Fails for a code outside 0..65535, which the JVM rejects with
/// `Value out of range for char`. A surrogate half is its escape
/// ([`utf16::unit_char`], #1283).
fn char_of(v: &Value) -> Result<char, String> {
    if let Value::Char(c) = v {
        return Ok(*c);
    }
    let n = long_of(v)?;
    let code = u16::try_from(n).map_err(|_| format!("Value out of range for char: {n}"))?;
    Ok(utf16::unit_char(code))
}

/// The BigInt that the reader's canonical decimal `text` denotes.
///
/// # Errors
///
/// Fails when the value lies beyond the 128-bit range the interpreter supports.
fn bigint_literal(text: &str) -> Result<i128, String> {
    text.parse()
        .map_err(|_| format!("BigInt {text}N excede os 128 bits suportados na expansão de macros"))
}

#[cfg(test)]
#[path = "../../tests/unit/numbers/mod.rs"]
mod tests;

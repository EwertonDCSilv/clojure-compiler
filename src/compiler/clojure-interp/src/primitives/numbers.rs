//! Numeric primitives of the bootstrap `clojure.core`: arithmetic and numeric
//! comparison over the interpreter's integers and doubles.
//!
//! Integer arithmetic is checked: overflow is an error rather than a
//! promotion, and an inexact integer division fails, since ratios are
//! unsupported. A double operand makes the result a double.

use super::{install_fn, one, two};
use crate::Interp;
use clojure_value::Value;

/// Internal numeric classification for mixed integer/float arithmetic.
#[derive(Clone, Copy)]
pub(super) enum Num {
    I(i64),
    F(f64),
}

/// Numeric view of `v`, or an `esperava número` error.
pub(super) fn as_num(v: &Value) -> Result<Num, String> {
    match v {
        Value::Int(n) => Ok(Num::I(*n)),
        Value::Float(x) => Ok(Num::F(*x)),
        other => Err(format!("esperava número, recebeu {}", other.type_name())),
    }
}

/// Value of a numeric result.
fn num_val(n: Num) -> Value {
    match n {
        Num::I(i) => Value::Int(i),
        Num::F(f) => Value::Float(f),
    }
}

/// `n` as a double.
pub(super) fn to_f(n: Num) -> f64 {
    match n {
        Num::I(i) => i as f64,
        Num::F(f) => f,
    }
}

/// Installs the arithmetic and numeric comparison natives into `it`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "+", |a| fold_arith(a, Num::I(0), add));
    install_fn(it, "*", |a| fold_arith(a, Num::I(1), mul));
    install_fn(it, "-", |a| match a.len() {
        0 => Err("- requer ao menos 1 argumento".into()),
        1 => Ok(num_val(neg(as_num(&a[0])?))),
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
    install_fn(it, "quot", |a| {
        int_binop(a, |x, y| {
            if y == 0 {
                Err("divisão por zero".into())
            } else {
                Ok(x / y)
            }
        })
    });
    install_fn(it, "rem", |a| {
        int_binop(a, |x, y| {
            if y == 0 {
                Err("divisão por zero".into())
            } else {
                Ok(x % y)
            }
        })
    });
    install_fn(it, "mod", |a| {
        int_binop(a, |x, y| {
            if y == 0 {
                Err("divisão por zero".into())
            } else {
                Ok(x.rem_euclid(y))
            }
        })
    });
    install_fn(it, "max", |a| fold_cmp(a, true));
    install_fn(it, "min", |a| fold_cmp(a, false));
    install_fn(it, "abs", |a| match as_num(one(a)?)? {
        Num::I(i) => Ok(Value::Int(i.abs())),
        Num::F(f) => Ok(Value::Float(f.abs())),
    });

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

/// Sum with checked integer overflow; a double operand gives a double.
fn add(a: Num, b: Num) -> Result<Num, String> {
    Ok(match (a, b) {
        (Num::I(x), Num::I(y)) => Num::I(x.checked_add(y).ok_or("overflow em +")?),
        _ => Num::F(to_f(a) + to_f(b)),
    })
}
/// Difference, with the overflow and promotion rules of `add`.
fn sub(a: Num, b: Num) -> Result<Num, String> {
    Ok(match (a, b) {
        (Num::I(x), Num::I(y)) => Num::I(x.checked_sub(y).ok_or("overflow em -")?),
        _ => Num::F(to_f(a) - to_f(b)),
    })
}
/// Product, with the overflow and promotion rules of `add`.
fn mul(a: Num, b: Num) -> Result<Num, String> {
    Ok(match (a, b) {
        (Num::I(x), Num::I(y)) => Num::I(x.checked_mul(y).ok_or("overflow em *")?),
        _ => Num::F(to_f(a) * to_f(b)),
    })
}
/// Quotient; inexact integer division fails, since ratios are unsupported.
fn div(a: Num, b: Num) -> Result<Num, String> {
    match (a, b) {
        (Num::I(_), Num::I(0)) => Err("divisão por zero".into()),
        (Num::I(x), Num::I(y)) => {
            if x % y == 0 {
                Ok(Num::I(x / y))
            } else {
                Err(format!(
                    "ratios não são suportados no MVP: {x}/{y} (ver specs/LANGUAGE_SCOPE.md)"
                ))
            }
        }
        _ => Ok(Num::F(to_f(a) / to_f(b))),
    }
}
/// Negation.
fn neg(a: Num) -> Num {
    match a {
        Num::I(i) => Num::I(-i),
        Num::F(f) => Num::F(-f),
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

/// Applies `op` to the first two arguments, which must be integers.
fn int_binop(a: &[Value], op: fn(i64, i64) -> Result<i64, String>) -> Result<Value, String> {
    two(a)?;
    let (x, y) = match (&a[0], &a[1]) {
        (Value::Int(x), Value::Int(y)) => (*x, *y),
        _ => return Err("operação requer inteiros".into()),
    };
    Ok(Value::Int(op(x, y)?))
}

/// `max` or `min`: compares as doubles and returns the winning operand unchanged.
fn fold_cmp(a: &[Value], want_max: bool) -> Result<Value, String> {
    if a.is_empty() {
        return Err("min/max requer ao menos 1 argumento".into());
    }
    let mut best = as_num(&a[0])?;
    for v in &a[1..] {
        let n = as_num(v)?;
        let take = if want_max {
            to_f(n) > to_f(best)
        } else {
            to_f(n) < to_f(best)
        };
        if take {
            best = n;
        }
    }
    Ok(num_val(best))
}

/// Whether `pred` holds for each adjacent pair, compared as doubles; NaN fails.
fn num_chain(a: &[Value], pred: fn(std::cmp::Ordering) -> bool) -> Result<Value, String> {
    for w in a.windows(2) {
        let x = to_f(as_num(&w[0])?);
        let y = to_f(as_num(&w[1])?);
        let ord = x.partial_cmp(&y).ok_or("comparação com NaN")?;
        if !pred(ord) {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

//! `compare` for the bootstrap `clojure.core` (#1233).
//!
//! The result follows `clojure.lang.Util.compare` on Clojure/JVM 1.12.5:
//! nil sorts first, numbers give -1, 0 or 1 (a NaN compares equal, as
//! `Numbers.compare`), and the `Comparable` types give their `compareTo`
//! value. Strings return the difference of the first differing UTF-16 code
//! units, or of the lengths; chars the difference of their code points;
//! keywords and symbols compare namespace, then name, a name without a
//! namespace first. Vectors compare by length, then element by element.
//! Other pairs, and values of different types, are not comparable.

use super::install_fn;
use super::numbers::{self, as_num};
use crate::Interp;
use clojure_syntax::Name;
use clojure_value::{PVec, Value};
use std::cmp::Ordering;

/// Installs `compare` into `it`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "compare", |args| match args {
        [a, b] => compare_values(a, b).map(Value::Int),
        _ => Err(format!(
            "compare: esperava 2 argumentos, recebeu {}",
            args.len()
        )),
    });
}

/// The `compare` value of `a` and `b`: negative, zero or positive.
///
/// # Errors
///
/// Returns a Portuguese message when the values are not comparable.
pub(crate) fn compare_values(a: &Value, b: &Value) -> Result<i64, String> {
    match (a.unmeta(), b.unmeta()) {
        (Value::Nil, Value::Nil) => Ok(0),
        (Value::Nil, _) => Ok(-1),
        (_, Value::Nil) => Ok(1),
        (a @ (Value::Int(_) | Value::BigInt(_) | Value::Float(_)), b) => compare_numbers(a, b),
        (Value::Str(x), Value::Str(y)) => Ok(compare_text(x, y)),
        (Value::Char(x), Value::Char(y)) => Ok(i64::from(*x as u32) - i64::from(*y as u32)),
        (Value::Bool(x), Value::Bool(y)) => Ok(sign(x.cmp(y))),
        (Value::Keyword(x), Value::Keyword(y)) | (Value::Symbol(x), Value::Symbol(y)) => {
            Ok(compare_names(x, y))
        }
        (Value::Vector(x), Value::Vector(y)) => compare_vectors(x, y),
        _ if super::identical(a, b) => Ok(0),
        (a, b) => Err(not_comparable(a, b)),
    }
}

/// Numbers `a` and `b` ordered as `Numbers.compare`: -1, 0 or 1.
fn compare_numbers(a: &Value, b: &Value) -> Result<i64, String> {
    let (x, y) = (as_num(a)?, as_num(b).map_err(|_| not_comparable(a, b))?);
    // A NaN operand compares equal, as `Numbers.compare` on the JVM.
    Ok(numbers::compare(x, y).map_or(0, sign))
}

/// `String.compareTo`: the difference of the first differing UTF-16 code
/// units, else of the lengths in code units.
fn compare_text(a: &str, b: &str) -> i64 {
    let mut left = a.encode_utf16();
    let mut right = b.encode_utf16();
    loop {
        match (left.next(), right.next()) {
            (Some(x), Some(y)) if x != y => return i64::from(x) - i64::from(y),
            (Some(_), Some(_)) => {}
            (rest_a, rest_b) => {
                let remaining = |first: Option<u16>, rest: std::str::EncodeUtf16| {
                    first.map_or(0, |_| 1 + rest.count() as i64)
                };
                return remaining(rest_a, left) - remaining(rest_b, right);
            }
        }
    }
}

/// `Symbol.compareTo`: a name without a namespace sorts first, then the
/// namespaces, then the names, each compared as strings.
fn compare_names(a: &Name, b: &Name) -> i64 {
    match (&a.ns, &b.ns) {
        (None, Some(_)) => -1,
        (Some(_), None) => 1,
        (Some(x), Some(y)) if x != y => compare_text(x, y),
        _ => compare_text(&a.name, &b.name),
    }
}

/// `APersistentVector.compareTo`: the shorter vector first, else the first
/// non-zero comparison of elements at the same index.
fn compare_vectors(a: &PVec, b: &PVec) -> Result<i64, String> {
    if a.len() != b.len() {
        return Ok(sign(a.len().cmp(&b.len())));
    }
    for (x, y) in a.iter().zip(b.iter()) {
        let order = compare_values(x, y)?;
        if order != 0 {
            return Ok(order);
        }
    }
    Ok(0)
}

/// -1, 0 or 1 for `order`.
fn sign(order: Ordering) -> i64 {
    order as i64
}

/// The error for two values `compare` cannot order.
fn not_comparable(a: &Value, b: &Value) -> String {
    format!(
        "compare: não é possível comparar {} com {}",
        a.type_name(),
        b.type_name()
    )
}

#[cfg(test)]
#[path = "../../tests/unit/ordering/mod.rs"]
mod tests;

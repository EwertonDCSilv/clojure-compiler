//! The JVM hash codes of `case` test constants (#1232).
//!
//! The JVM `case` macro computes its dispatch table at expansion time from
//! `clojure.lang.Util/hash` of each test constant, which is the Java
//! `hashCode` of the constant: `Long.hashCode` of an integer,
//! `Double.hashCode` of a floating-point number,
//! `String.hashCode` of a string, `Symbol.hashCode` and `Keyword.hashCode`
//! (the symbol's hash plus a constant, not the Murmur3 `hasheq`). [`hash_code`]
//! reproduces those values for the literal forms a `case` test can be, so the
//! native expansion prints the same `case*` table as Clojure 1.12.5.
//!
//! A ratio, BigInt or BigDecimal literal hashes as the number it reads as,
//! through [`Exact`] (#1251).
//!
//! The functions are pure and total over the forms they accept; a form whose
//! JVM hash is not reproduced here (a regex, a tagged literal, a number
//! beyond `i128`) yields `None`, and the caller keeps its linear expansion.

use super::exact_number::Exact;
use clojure_syntax::{Form, Name};

/// The golden-ratio constant the JVM adds when combining hashes.
const GOLDEN: u32 = 0x9e37_79b9;

/// `clojure.lang.Util/hash` of the literal `form`, or `None` when its JVM
/// hash is not reproduced.
pub fn hash_code(form: &Form) -> Option<i32> {
    match form.strip_meta() {
        Form::Nil => Some(0),
        Form::Bool(true) => Some(1231),
        Form::Bool(false) => Some(1237),
        Form::Int(value) => Some(long_hash_code(*value)),
        // `Double.hashCode` is `Long.hashCode` of the value's bits.
        Form::Float(value) => Some(long_hash_code(value.to_bits() as i64)),
        Form::Str(text) => Some(string_hash_code(text)),
        Form::Char(c) => char_hash_code(*c),
        Form::Symbol(name) => Some(symbol_hash_code(name)),
        Form::Keyword(name) => Some(keyword_hash(name)),
        // A list constant is a reader literal call: a ratio, BigInt or
        // BigDecimal.
        Form::List(_) => Exact::of(form).map(|exact| exact.hash_code()),
        Form::Vector(items) => list_hash_code(items),
        _ => None,
    }
}

/// `Long.hashCode`: the two halves of `value` combined with `^`.
pub fn long_hash_code(value: i64) -> i32 {
    // The JVM truncates the 64-bit xor to its low 32 bits.
    (value ^ ((value as u64) >> 32) as i64) as i32
}

/// `String.hashCode` over the UTF-16 units of `text`.
pub fn string_hash_code(text: &str) -> i32 {
    text.encode_utf16().fold(0i32, |h, unit| {
        h.wrapping_mul(31).wrapping_add(i32::from(unit))
    })
}

/// `Character.hashCode`: the UTF-16 unit of a character in the Basic
/// Multilingual Plane; `None` for one outside it, which the JVM reader rejects.
fn char_hash_code(c: char) -> Option<i32> {
    let mut units = [0u16; 2];
    match c.encode_utf16(&mut units) {
        [unit] => Some(i32::from(*unit)),
        _ => None,
    }
}

/// `Symbol.hashCode`: `Util.hashCombine` of the name's and the namespace's
/// `String.hashCode`, 0 for no namespace.
fn symbol_hash_code(name: &Name) -> i32 {
    let ns = name.ns.as_deref().map_or(0, string_hash_code);
    hash_combine(string_hash_code(&name.name), ns)
}

/// `Keyword.hashCode`: the symbol's `hashCode` plus the golden-ratio
/// constant. The `case` macro hashes with `hashCode`, not with the Murmur3
/// `hasheq` that `clojure.core/hash` returns.
fn keyword_hash(name: &Name) -> i32 {
    (symbol_hash_code(name) as u32).wrapping_add(GOLDEN) as i32
}

/// `List.hashCode` of a vector constant: `31 * h + hash(item)` from 1.
fn list_hash_code(items: &[clojure_syntax::SForm]) -> Option<i32> {
    items.iter().try_fold(1i32, |h, item| {
        Some(h.wrapping_mul(31).wrapping_add(hash_code(&item.node)?))
    })
}

/// `clojure.lang.Util/hashCombine`:
/// `seed ^ (hash + 0x9e3779b9 + (seed << 6) + (seed >> 2))`.
fn hash_combine(seed: i32, hash: i32) -> i32 {
    let mixed = (hash as u32)
        .wrapping_add(GOLDEN)
        .wrapping_add((seed as u32) << 6)
        .wrapping_add((seed >> 2) as u32);
    seed ^ mixed as i32
}

#[cfg(test)]
#[path = "../../tests/unit/macros/jvm_hash/mod.rs"]
mod tests;

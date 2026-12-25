//! Data values invoked as functions in the build-time interpreter (#1055).
//!
//! As in Clojure, a keyword, symbol, map, set or vector in operator position
//! looks up its argument: `(:k m)`, `('k m)`, `({:a 1} :a)`, `(#{:a} :a)` and
//! `([10 20] 1)`. A transient looks up through the collection it holds
//! (#1360).
//! Macro helpers use them as predicates (`(filter #{x} xs)`) and lookups.
//! Every other value is not callable here and is left to the caller.

use crate::primitives;
use clojure_value::Value;

/// Calls the data value `f` with `args`, or `None` when `f` is not data.
///
/// - a keyword or symbol takes a collection and an optional default, and
///   looks itself up there;
/// - a map takes a key and an optional default for a missing key;
/// - a set takes one value and returns it when it is a member, else nil;
/// - a vector takes an integer index; an index outside it is an error.
///
/// # Errors
///
/// Returns a Portuguese message for a wrong argument count (see
/// [`rejects_count`]), a non-integer
/// vector index or an index out of bounds.
pub(crate) fn invoke(f: &Value, args: &[Value]) -> Option<Result<Value, String>> {
    let result = match (f, args) {
        (Value::Keyword(_) | Value::Symbol(_), [coll]) => Ok(primitives::get(coll.unmeta(), f)),
        (Value::Keyword(_) | Value::Symbol(_), [coll, default]) => {
            Ok(map_get_or(coll.unmeta(), f, default))
        }
        (Value::Map(_), [key]) | (Value::Set(_), [key]) => Ok(primitives::get(f, key)),
        (Value::Map(_), [key, default]) => Ok(map_get_or(f, key, default)),
        (Value::Vector(items), [index]) => vector_get(items, index),
        (Value::Keyword(_) | Value::Symbol(_), _)
        | (Value::Map(_) | Value::Set(_) | Value::Vector(_), _) => Err(format!(
            "aridade errada: {} recebeu {} args",
            f.type_name(),
            args.len()
        )),
        (Value::Host(_), _) => return invoke(&primitives::transient_held(f)?, args),
        _ => return None,
    };
    Some(result)
}

/// Whether `f` is a data value that rejects `count` arguments, which the
/// JVM reports as an `ArityException`: a keyword, symbol or map takes 1 or 2,
/// a set or vector only 1.
pub(crate) fn rejects_count(f: &Value, count: usize) -> bool {
    match f {
        Value::Keyword(_) | Value::Symbol(_) | Value::Map(_) => !(1..=2).contains(&count),
        Value::Set(_) | Value::Vector(_) => count != 1,
        _ => false,
    }
}

/// The value of `key` in map `map`, or `default` when the key is absent.
fn map_get_or(map: &Value, key: &Value, default: &Value) -> Value {
    match primitives::contains(map, key) {
        true => primitives::get(map, key),
        false => default.clone(),
    }
}

/// Item `index` of a vector called as a function.
fn vector_get(items: &clojure_value::PVec, index: &Value) -> Result<Value, String> {
    let Value::Int(index) = index else {
        return Err(format!(
            "vetor como fn requer índice inteiro, recebeu {}",
            index.type_name()
        ));
    };
    usize::try_from(*index)
        .ok()
        .and_then(|index| items.get(index).cloned())
        .ok_or_else(|| format!("índice fora dos limites: {index}"))
}

#[cfg(test)]
#[path = "../tests/unit/callable_data/mod.rs"]
mod tests;

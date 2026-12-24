//! Data values invoked as functions in the build-time interpreter (#1055).
//!
//! As in Clojure, a keyword, map, set or vector in operator position looks up
//! its argument: `(:k m)`, `({:a 1} :a)`, `(#{:a} :a)` and `([10 20] 1)`.
//! Macro helpers use them as predicates (`(filter #{x} xs)`) and lookups.
//! Every other value is not callable here and is left to the caller.

use crate::primitives;
use clojure_value::Value;

/// Calls the data value `f` with `args`, or `None` when `f` is not data.
///
/// - a keyword takes a single collection and looks itself up;
/// - a map takes a key and an optional default for a missing key;
/// - a set takes one value and returns it when it is a member, else nil;
/// - a vector takes an integer index; an index outside it is an error.
///
/// # Errors
///
/// Returns a Portuguese message for a wrong argument count, a non-integer
/// vector index or an index out of bounds.
pub(crate) fn invoke(f: &Value, args: &[Value]) -> Option<Result<Value, String>> {
    let result = match (f, args) {
        (Value::Keyword(_), [coll]) => Ok(primitives::get(coll.unmeta(), f)),
        (Value::Keyword(_), _) => Err("keyword como fn requer 1 argumento (o mapa)".into()),
        (Value::Map(_), [key]) | (Value::Set(_), [key]) => Ok(primitives::get(f, key)),
        (Value::Map(_), [key, default]) => Ok(map_get_or(f, key, default)),
        (Value::Vector(items), [index]) => vector_get(items, index),
        (Value::Map(_) | Value::Set(_) | Value::Vector(_), _) => Err(format!(
            "aridade errada: {} recebeu {} args",
            f.type_name(),
            args.len()
        )),
        _ => return None,
    };
    Some(result)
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

//! Collection natives that build-time macros call while they expand (#1070,
//! #1071).
//!
//! `empty`, `disj`, `sequential?`, `identical?`, `peek` and `namespace` of
//! `clojure.core`. `clojure.set` comes from the compiler's embedded source,
//! which the loader reads on first use (#1236).

use super::{host_objects, install_fn, is_uncounted, string_builders, transients, two};
use crate::Interp;
use clojure_value::{List, NativeFn, Value};
use std::rc::Rc;

/// Installs the collection natives into `it`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "nth", |a| {
        two(a)?;
        let idx = match &a[1] {
            Value::Int(i) => *i,
            _ => return Err("nth: índice deve ser inteiro".into()),
        };
        nth(&a[0], idx, a.get(2).cloned())
    });
    install_fn(it, "empty", |a| Ok(empty(single("empty", a)?)));
    // `disj` keeps the set's form, sorted or hashed, and its metadata
    // (#1392); `(disj nil k)` is nil.
    install_fn(it, "disj", disj);
    install_fn(it, "sequential?", |a| {
        let value = single("sequential?", a)?;
        let eduction = matches!(value, Value::Host(o) if o.class == "clojure.core.Eduction");
        Ok(Value::Bool(
            eduction
                || matches!(
                    value,
                    Value::List(_) | Value::Vector(_) | Value::Cons(_) | Value::LazySeq(_)
                ),
        ))
    });
    let identical_fn = |a: &[Value]| match a {
        [x, y] => Ok(Value::Bool(identical(x, y))),
        _ => Err(format!(
            "identical?: esperava 2 argumentos, recebeu {}",
            a.len()
        )),
    };
    // It sees the metadata wrappers: `(with-meta v m)` is another object (#1196).
    let native = NativeFn::keeping_meta("identical?", identical_fn);
    it.define("identical?", Value::Native(native));
    install_fn(it, "peek", |a| peek(single("peek", a)?));
    // Primitive of the compiled core's tranche (#1197): a map entry is a
    // `[key value]` vector here. It keeps the metadata of the key and the
    // value, so a record value stays one (#1267).
    let entry = |a: &[Value]| match a {
        [key, value] => Ok(Value::Vector(clojure_value::PVec::from(vec![
            key.clone(),
            value.clone(),
        ]))),
        _ => Err("__cljn-map-entry requer chave e valor".to_string()),
    };
    let native = NativeFn::keeping_meta("__cljn-map-entry", entry);
    it.define("__cljn-map-entry", Value::Native(native));
    install_fn(it, "namespace", |a| match single("namespace", a)? {
        Value::Keyword(n) | Value::Symbol(n) => Ok(n.ns.as_deref().map_or(Value::Nil, Value::str)),
        other => Err(format!(
            "namespace: esperava keyword ou símbolo, recebeu {}",
            other.type_name()
        )),
    });
}

/// The only argument of `name`, or an arity error.
fn single<'a>(name: &str, a: &'a [Value]) -> Result<&'a Value, String> {
    match a {
        [value] => Ok(value),
        _ => Err(format!("{name}: esperava 1 argumento, recebeu {}", a.len())),
    }
}

/// `disj`: the set `a[0]` without the members `a[1..]`, nil for nil.
///
/// # Errors
///
/// Fails without arguments and for a value other than a set or nil.
fn disj(a: &[Value]) -> Result<Value, String> {
    match a {
        [] => Err("disj requer ao menos o conjunto".into()),
        [Value::Nil, ..] => Ok(Value::Nil),
        [Value::Set(set), keys @ ..] => Ok(Value::Set(
            keys.iter().fold(set.clone(), |set, key| set.remove(key)),
        )),
        [other, ..] => Err(format!(
            "disj: esperava conjunto, recebeu {}",
            other.type_name()
        )),
    }
}

/// `(empty coll)`: an empty collection of the same kind, a sorted one in the
/// same order (#1392), or nil for any value that is not a collection, as on
/// the JVM.
fn empty(value: &Value) -> Value {
    match value {
        Value::List(_) => Value::List(List::empty()),
        Value::Vector(_) => Value::Vector(clojure_value::PVec::new()),
        Value::Map(map) if map.sorted_pairs().is_some() => Value::Map(map.empty_like()),
        Value::Map(_) => Value::Map(clojure_value::PMap::new()),
        Value::Set(set) if set.sorted_items().is_some() => Value::Set(set.empty_like()),
        Value::Set(_) => Value::Set(clojure_value::PSet::new()),
        other => super::queue_items(other)
            .map_or(Value::Nil, |_| super::queue_of(clojure_value::PVec::new())),
    }
}

/// `peek`: the last element of a vector, the first of a list, or nil when
/// empty or nil.
///
/// # Errors
///
/// Fails for another collection, as the JVM's `ClassCastException`.
fn peek(coll: &Value) -> Result<Value, String> {
    match coll {
        Value::Nil => Ok(Value::Nil),
        Value::Vector(items) => Ok(items.last().cloned().unwrap_or(Value::Nil)),
        Value::List(list) => Ok(match &**list {
            List::Cons { head, .. } => head.clone(),
            List::Empty => Value::Nil,
        }),
        other if super::queue_items(other).is_some() => Ok(super::first(other)),
        other => Err(format!(
            "peek: esperava vetor ou lista, recebeu {}",
            other.type_name()
        )),
    }
}

/// `identical?`: the same object on the JVM. A value with metadata is its
/// own object, as `with-meta` copies it. Collections, strings, symbols,
/// functions and references compare by allocation. Keywords are interned, and
/// nil and booleans are singletons. Equal longs from -128 to 127 and ASCII
/// characters are identical because the JVM caches their boxes.
pub(crate) fn identical(x: &Value, y: &Value) -> bool {
    match (x, y) {
        (Value::Meta(a), Value::Meta(b)) => Rc::ptr_eq(a, b),
        (Value::Meta(_), _) | (_, Value::Meta(_)) => false,
        (Value::Nil, Value::Nil) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Int(a), Value::Int(b)) => a == b && (-128..=127).contains(a),
        (Value::Char(a), Value::Char(b)) => a == b && a.is_ascii(),
        (Value::Keyword(a), Value::Keyword(b)) => a == b,
        (Value::Str(a), Value::Str(b)) => clojure_value::Text::ptr_eq(a, b),
        (Value::Regex(a), Value::Regex(b)) => std::sync::Arc::ptr_eq(a, b),
        (Value::Symbol(a), Value::Symbol(b)) => Rc::ptr_eq(a, b),
        (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b),
        (Value::Vector(a), Value::Vector(b)) => a.ptr_eq(b),
        (Value::Set(a), Value::Set(b)) => a.ptr_eq(b),
        (Value::Map(a), Value::Map(b)) => a.ptr_eq(b),
        (Value::Fn(a), Value::Fn(b)) => Rc::ptr_eq(a, b),
        (Value::Native(a), Value::Native(b)) => Rc::ptr_eq(a, b),
        (Value::Atom(a), Value::Atom(b)) => Rc::ptr_eq(a, b),
        (Value::Exception(a), Value::Exception(b)) => Rc::ptr_eq(a, b),
        (Value::Var(a), Value::Var(b)) => Rc::ptr_eq(a, b),
        (Value::Namespace(a), Value::Namespace(b)) => Rc::ptr_eq(a, b),
        (Value::Delay(a), Value::Delay(b)) => Rc::ptr_eq(a, b),
        (Value::LazySeq(a), Value::LazySeq(b)) => Rc::ptr_eq(a, b),
        (Value::Cons(a), Value::Cons(b)) => Rc::ptr_eq(a, b),
        (Value::Host(a), Value::Host(b)) => Rc::ptr_eq(a, b),
        (Value::Writer(a), Value::Writer(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

/// Item `idx` of a vector, list, string, native array or string builder,
/// else `default` or an error.
pub(super) fn nth(v: &Value, idx: i64, default: Option<Value>) -> Result<Value, String> {
    if let Some(items) = host_objects::array_items(v).or_else(|| string_builders::chars(v)) {
        return nth(&Value::Vector(items), idx, default);
    }
    if let Some(coll) = transients::held(v) {
        return nth(&coll, idx, default);
    }
    if matches!(v, Value::Nil) {
        return Ok(default.unwrap_or(Value::Nil));
    }
    if is_uncounted(v) {
        return Err("nth: valor não indexado".into());
    }
    if idx < 0 {
        return default.ok_or_else(|| "nth: índice fora dos limites".into());
    }
    let i = idx as usize;
    let got = match v {
        Value::Vector(v) => v.get(i).cloned(),
        Value::List(l) => l.iter().nth(i).cloned(),
        Value::Str(s) => s.unit_at(i).map(Value::Char),
        _ => None,
    };
    got.or(default)
        .ok_or_else(|| "nth: índice fora dos limites".into())
}

#[cfg(test)]
#[path = "../../tests/unit/collections/mod.rs"]
mod tests;

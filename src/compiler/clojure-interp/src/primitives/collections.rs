//! Collection natives that build-time macros call while they expand (#1070,
//! #1071).
//!
//! `empty`, `sequential?`, `identical?`, `peek` and `namespace` of `clojure.core`, and
//! `union`, `difference` and `intersection` of `clojure.set`, stored under
//! their qualified names as [`crate::strings`] stores `clojure.string`.
//! Interpreter sets hold their items in the JVM hash order (#1201), so a
//! result set prints and iterates as the compiled program's.

use super::install_fn;
use crate::Interp;
use clojure_value::{List, NativeFn, Value};
use std::rc::Rc;

/// Installs the collection natives into `it`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "empty", |a| Ok(empty(single("empty", a)?)));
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
    // `[key value]` vector here.
    install_fn(it, "__cljn-map-entry", |a| match a {
        [key, value] => Ok(Value::Vector(Rc::new(vec![key.clone(), value.clone()]))),
        _ => Err("__cljn-map-entry requer chave e valor".to_string()),
    });
    install_fn(it, "namespace", |a| match single("namespace", a)? {
        Value::Keyword(n) | Value::Symbol(n) => Ok(n.ns.as_deref().map_or(Value::Nil, Value::str)),
        other => Err(format!(
            "namespace: esperava keyword ou símbolo, recebeu {}",
            other.type_name()
        )),
    });
    install_fn(it, "clojure.set/union", |a| {
        let mut items = Vec::new();
        for set in a {
            for x in set_items("union", set)? {
                if !items.contains(x) {
                    items.push(x.clone());
                }
            }
        }
        Ok(Value::Set(Rc::new(super::in_hash_order(items))))
    });
    install_fn(it, "clojure.set/difference", |a| {
        keep_of_first("difference", a, |x, others| {
            others.iter().all(|s| !s.contains(x))
        })
    });
    install_fn(it, "clojure.set/intersection", |a| {
        keep_of_first("intersection", a, |x, others| {
            others.iter().all(|s| s.contains(x))
        })
    });
}

/// The only argument of `name`, or an arity error.
fn single<'a>(name: &str, a: &'a [Value]) -> Result<&'a Value, String> {
    match a {
        [value] => Ok(value),
        _ => Err(format!("{name}: esperava 1 argumento, recebeu {}", a.len())),
    }
}

/// `(empty coll)`: an empty collection of the same kind, or nil for any value
/// that is not a collection, as on the JVM.
fn empty(value: &Value) -> Value {
    match value {
        Value::List(_) => Value::List(List::empty()),
        Value::Vector(_) => Value::Vector(Rc::new(Vec::new())),
        Value::Map(_) => Value::Map(Rc::new(Vec::new())),
        Value::Set(_) => Value::Set(Rc::new(Vec::new())),
        _ => Value::Nil,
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
        (Value::Str(a), Value::Str(b)) => Rc::ptr_eq(a, b),
        (Value::Regex(a), Value::Regex(b)) => std::sync::Arc::ptr_eq(a, b),
        (Value::Symbol(a), Value::Symbol(b)) => Rc::ptr_eq(a, b),
        (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b),
        (Value::Vector(a), Value::Vector(b)) | (Value::Set(a), Value::Set(b)) => Rc::ptr_eq(a, b),
        (Value::Map(a), Value::Map(b)) => Rc::ptr_eq(a, b),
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
        _ => false,
    }
}

/// The elements of a set argument of `clojure.set/name`; nil has none.
fn set_items<'a>(name: &str, value: &'a Value) -> Result<&'a [Value], String> {
    match value {
        Value::Set(items) => Ok(items),
        Value::Nil => Ok(&[]),
        other => Err(format!(
            "clojure.set/{name}: esperava conjunto, recebeu {}",
            other.type_name()
        )),
    }
}

/// The elements of the first set that satisfy `keep` against the other sets,
/// in its hash order; `(difference s)` and `(intersection s)` give `s`.
fn keep_of_first(
    name: &str,
    a: &[Value],
    keep: impl Fn(&Value, &[&[Value]]) -> bool,
) -> Result<Value, String> {
    let Some((first, rest)) = a.split_first() else {
        return Err(format!("clojure.set/{name}: esperava ao menos 1 argumento"));
    };
    let others = rest
        .iter()
        .map(|set| set_items(name, set))
        .collect::<Result<Vec<_>, _>>()?;
    let items = set_items(name, first)?;
    let kept = items.iter().filter(|x| keep(x, &others)).cloned().collect();
    Ok(Value::Set(Rc::new(kept)))
}

#[cfg(test)]
#[path = "../../tests/unit/collections/mod.rs"]
mod tests;

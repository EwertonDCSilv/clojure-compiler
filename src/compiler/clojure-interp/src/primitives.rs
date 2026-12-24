//! Rust primitives installed into the bootstrap `clojure.core`.
//!
//! This module owns operations that require host arithmetic, collection access,
//! printing, or constructors. Higher-level functions are evaluated from
//! `core.clj`. Primitive errors are Portuguese strings; the interpreter adds the
//! source call-site when it converts them to `EvalError`.

use crate::Interp;
use clojure_value::{pr_str, print_str, List, NativeFn, Value};
use std::rc::Rc;

#[path = "primitives/bits.rs"]
mod bits;
#[path = "primitives/collections.rs"]
mod collections;
#[path = "primitives/format.rs"]
mod format;
#[path = "primitives/hashing.rs"]
mod hashing;
#[path = "primitives/host_objects.rs"]
mod host_objects;
#[path = "primitives/numbers.rs"]
mod numbers;
#[path = "primitives/ordering.rs"]
mod ordering;
#[path = "primitives/partition.rs"]
mod partition;
#[path = "primitives/runtime_math.rs"]
mod runtime_math;
#[path = "primitives/runtime_strings.rs"]
mod runtime_strings;
#[path = "primitives/symbols.rs"]
mod symbols;

pub(crate) use collections::identical;
pub(crate) use hashing::in_hash_order;
use numbers::{as_num, to_f, Num};

/// Defines the native `name` in `it`.
fn install_fn(
    it: &mut Interp,
    name: &'static str,
    f: impl Fn(&[Value]) -> Result<Value, String> + 'static,
) {
    it.define(name, Value::Native(NativeFn::new(name, f)));
}

/// Defines native `name`, which stores its arguments as collection elements and
/// so receives them with their metadata: a symbol that a macro annotated with
/// `vary-meta` keeps it inside the list that syntax-quote builds (#1093).
fn install_element_fn(
    it: &mut Interp,
    name: &'static str,
    f: impl Fn(&[Value]) -> Result<Value, String> + 'static,
) {
    it.define(name, Value::Native(NativeFn::keeping_meta(name, f)));
}

/// Installs the arithmetic, comparison (`compare` included), collection,
/// printing and `range` natives.
pub(crate) fn install(it: &mut Interp) {
    numbers::install(it);
    hashing::install(it);
    format::install(it);
    bits::install(it);
    partition::install(it);
    collections::install(it);
    host_objects::install(it);
    runtime_strings::install(it);
    runtime_math::install(it);
    ordering::install(it);

    // -- Comparison -------------------------------------------------------
    install_fn(it, "=", |a| Ok(Value::Bool(all_eq(a))));
    install_fn(it, "not=", |a| Ok(Value::Bool(!all_eq(a))));

    // -- Predicates -------------------------------------------------------
    install_fn(it, "not", |a| Ok(Value::Bool(!one(a)?.is_truthy())));
    install_fn(it, "nil?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Nil)))
    });
    install_fn(it, "some?", |a| {
        Ok(Value::Bool(!matches!(one(a)?, Value::Nil)))
    });
    install_fn(it, "true?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Bool(true))))
    });
    install_fn(it, "false?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Bool(false))))
    });
    install_fn(it, "zero?", |a| {
        Ok(Value::Bool(
            matches!(as_num(one(a)?)?, Num::I(0))
                || matches!(as_num(one(a)?)?, Num::F(f) if f == 0.0),
        ))
    });
    install_fn(it, "pos?", |a| {
        Ok(Value::Bool(to_f(as_num(one(a)?)?) > 0.0))
    });
    install_fn(it, "neg?", |a| {
        Ok(Value::Bool(to_f(as_num(one(a)?)?) < 0.0))
    });
    install_fn(it, "even?", |a| Ok(Value::Bool(int1(a)? % 2 == 0)));
    install_fn(it, "odd?", |a| Ok(Value::Bool(int1(a)? % 2 != 0)));
    install_fn(it, "number?", |a| {
        Ok(Value::Bool(matches!(
            one(a)?,
            Value::Int(_) | Value::BigInt(_) | Value::Float(_)
        )))
    });
    install_fn(it, "int?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Int(_))))
    });
    // A Long or a BigInt, the interpreter's integer classes (#1200).
    install_fn(it, "integer?", |a| {
        Ok(Value::Bool(matches!(
            one(a)?,
            Value::Int(_) | Value::BigInt(_)
        )))
    });
    // Interpreter seqs are lists, cons cells and lazy seqs (#1198).
    install_fn(it, "seq?", |a| {
        Ok(Value::Bool(matches!(
            one(a)?,
            Value::List(_) | Value::Cons(_) | Value::LazySeq(_)
        )))
    });
    install_fn(it, "string?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Str(_))))
    });
    install_fn(it, "char?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Char(_))))
    });
    install_fn(it, "keyword?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Keyword(_))))
    });
    install_fn(it, "symbol?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Symbol(_))))
    });
    install_fn(it, "map?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Map(_))))
    });
    install_fn(it, "vector?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Vector(_))))
    });
    install_fn(it, "list?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::List(_))))
    });
    install_fn(it, "set?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Set(_))))
    });
    install_fn(it, "fn?", |a| {
        Ok(Value::Bool(matches!(
            one(a)?,
            Value::Fn(_) | Value::Native(_)
        )))
    });
    install_fn(it, "coll?", |a| {
        Ok(Value::Bool(matches!(
            one(a)?,
            Value::List(_)
                | Value::Vector(_)
                | Value::Map(_)
                | Value::Set(_)
                | Value::Cons(_)
                | Value::LazySeq(_)
        )))
    });
    install_fn(it, "empty?", |a| Ok(Value::Bool(is_empty(one(a)?))));

    // -- Printing ---------------------------------------------------------
    install_fn(it, "str", |a| {
        let mut s = String::new();
        for v in a {
            match v {
                Value::Nil => {}
                Value::Regex(pattern) => s.push_str(pattern),
                _ => s.push_str(&print_str(v)),
            }
        }
        Ok(Value::str(s))
    });
    install_fn(it, "pr-str", |a| {
        Ok(Value::str(
            a.iter().map(pr_str).collect::<Vec<_>>().join(" "),
        ))
    });
    install_fn(it, "print-str", |a| {
        Ok(Value::str(
            a.iter().map(print_str).collect::<Vec<_>>().join(" "),
        ))
    });

    // -- Collection constructors -----------------------------------------
    install_element_fn(it, "list", |a| Ok(Value::List(List::from_vec(a.to_vec()))));
    install_element_fn(it, "vector", |a| Ok(Value::Vector(Rc::new(a.to_vec()))));
    install_fn(it, "vec", |a| {
        Ok(Value::Vector(Rc::new(seq_or_err(one(a)?)?)))
    });
    // `seq`/`concat` build the list values that syntax-quote output evaluates to.
    install_fn(it, "seq", |a| {
        let items = seq_or_err(one(a)?)?;
        Ok(if items.is_empty() {
            Value::Nil
        } else {
            Value::List(List::from_vec(items))
        })
    });
    install_fn(it, "concat", |a| {
        let mut items = Vec::new();
        for part in a {
            items.extend(seq_or_err(part)?);
        }
        Ok(Value::List(List::from_vec(items)))
    });
    install_fn(it, "hash-set", |a| {
        let mut v: Vec<Value> = Vec::new();
        for x in a {
            if !v.contains(x) {
                v.push(x.clone());
            }
        }
        Ok(Value::Set(Rc::new(in_hash_order(v))))
    });
    install_fn(it, "hash-map", |a| {
        if a.len() % 2 != 0 {
            return Err("hash-map requer número par de argumentos".into());
        }
        Ok(hash_map_of(a))
    });
    // Interpreter maps keep insertion order, so `array-map` shares `hash-map`.
    install_fn(it, "array-map", |a| {
        if a.len() % 2 != 0 {
            return Err("array-map requer número par de argumentos".into());
        }
        Ok(hash_map_of(a))
    });
    // `*ns*` is a symbol in this interpreter, so `ns-name` returns it unchanged;
    // a namespace object (#1194) gives its name.
    install_fn(it, "ns-name", |a| match one(a)? {
        Value::Symbol(n) => Ok(Value::Symbol(n.clone())),
        Value::Namespace(ns) => Ok(Value::symbol(clojure_syntax::Name::simple(&*ns.name))),
        other => Err(format!(
            "ns-name: esperava namespace, recebeu {}",
            other.type_name()
        )),
    });
    install_fn(it, "dissoc", dissoc);
    let counter = it.gensym.clone();
    install_fn(it, "gensym", move |a| crate::gensym::gensym(&counter, a));

    // -- Collection access ------------------------------------------------
    install_fn(it, "first", |a| Ok(first(one(a)?)));
    install_fn(it, "rest", |a| Ok(rest(one(a)?)));
    install_fn(it, "next", |a| {
        let r = rest(one(a)?);
        Ok(if is_empty(&r) { Value::Nil } else { r })
    });
    // `cons` and `conj` keep the metadata of the items they add, as a
    // macro's annotated symbol inside a syntax-quoted list needs (#1199).
    install_element_fn(it, "cons", |a| {
        two(a)?;
        Ok(cons(a[0].clone(), a[1].unmeta()))
    });
    install_element_fn(it, "conj", |a| {
        if a.is_empty() {
            return Err("conj requer ao menos a coleção".into());
        }
        let mut coll = a[0].unmeta().clone();
        for x in &a[1..] {
            coll = conj(coll, x.clone());
        }
        Ok(coll)
    });
    install_fn(it, "count", |a| Ok(Value::Int(count(one(a)?) as i64)));
    install_fn(it, "nth", |a| {
        two(a)?;
        let idx = match &a[1] {
            Value::Int(i) => *i,
            _ => return Err("nth: índice deve ser inteiro".into()),
        };
        nth(&a[0], idx, a.get(2).cloned())
    });
    // The default replaces only an absent key: `(get {:a nil} :a 9)` is nil.
    install_fn(it, "get", |a| {
        two(a)?;
        let found = get(&a[0], &a[1]);
        match a.get(2) {
            Some(default) if matches!(found, Value::Nil) && !contains(&a[0], &a[1]) => {
                Ok(default.clone())
            }
            _ => Ok(found),
        }
    });
    install_fn(it, "assoc", |a| {
        if a.len() < 3 || a.len() % 2 == 0 {
            return Err("assoc requer coleção e pares chave/valor".into());
        }
        assoc(a)
    });
    install_fn(it, "contains?", |a| {
        two(a)?;
        Ok(Value::Bool(contains(&a[0], &a[1])))
    });
    install_fn(it, "keys", |a| match one(a)? {
        Value::Map(m) => Ok(Value::List(List::from_vec(
            m.iter().map(|(k, _)| k.clone()).collect(),
        ))),
        Value::Nil => Ok(Value::Nil),
        _ => Err("keys requer um mapa".into()),
    });
    install_fn(it, "vals", |a| match one(a)? {
        Value::Map(m) => Ok(Value::List(List::from_vec(
            m.iter().map(|(_, v)| v.clone()).collect(),
        ))),
        Value::Nil => Ok(Value::Nil),
        _ => Err("vals requer um mapa".into()),
    });

    // -- Symbols and keywords --------------------------------------------
    install_fn(it, "name", |a| match one(a)? {
        Value::Keyword(n) | Value::Symbol(n) => Ok(Value::str(n.name.as_str())),
        Value::Str(s) => Ok(Value::Str(s.clone())),
        _ => Err("name requer keyword, símbolo ou string".into()),
    });
    install_fn(it, "keyword", symbols::keyword);
    install_fn(it, "symbol", symbols::symbol);

    // -- Range ------------------------------------------------------------
    install_fn(it, "range", range);
}

// -- Arity helpers --------------------------------------------------------

/// The first argument, or an error when there is none.
fn one(a: &[Value]) -> Result<&Value, String> {
    a.first().ok_or_else(|| "esperava 1 argumento".to_string())
}
/// Error unless there are at least two arguments.
fn two(a: &[Value]) -> Result<(), String> {
    if a.len() < 2 {
        Err("esperava ao menos 2 argumentos".into())
    } else {
        Ok(())
    }
}
/// The first argument as an integer.
fn int1(a: &[Value]) -> Result<i64, String> {
    match one(a)? {
        Value::Int(n) => Ok(*n),
        _ => Err("esperava inteiro".into()),
    }
}

/// Whether all arguments are equal.
fn all_eq(a: &[Value]) -> bool {
    a.windows(2).all(|w| w[0] == w[1])
}

// -- Collections ----------------------------------------------------------

/// Whether `v` is nil or an empty collection or string.
fn is_empty(v: &Value) -> bool {
    match v {
        Value::Nil => true,
        Value::List(l) => l.count() == 0,
        Value::Vector(v) => v.is_empty(),
        Value::Set(s) => s.is_empty(),
        Value::Map(m) => m.is_empty(),
        Value::Str(s) => s.is_empty(),
        _ => false,
    }
}

/// Item count, or character count of a string; 0 for nil and non-collections.
fn count(v: &Value) -> usize {
    match v {
        Value::Nil => 0,
        Value::List(l) => l.count(),
        Value::Vector(v) => v.len(),
        Value::Set(s) => s.len(),
        Value::Map(m) => m.len(),
        Value::Str(s) => s.chars().count(),
        _ => 0,
    }
}

/// First item of a list, vector, set or string; nil otherwise, maps included.
fn first(v: &Value) -> Value {
    match v {
        Value::List(l) => l.iter().next().cloned().unwrap_or(Value::Nil),
        Value::Vector(v) => v.first().cloned().unwrap_or(Value::Nil),
        Value::Set(s) => s.first().cloned().unwrap_or(Value::Nil),
        Value::Map(m) => m.first().map(map_entry).unwrap_or(Value::Nil),
        Value::Str(s) => s.chars().next().map(Value::Char).unwrap_or(Value::Nil),
        _ => Value::Nil,
    }
}

/// The items after the first, as a list.
fn rest(v: &Value) -> Value {
    let items: Vec<Value> = match v {
        Value::List(l) => l.iter().skip(1).cloned().collect(),
        Value::Vector(v) => v.iter().skip(1).cloned().collect(),
        Value::Set(s) => s.iter().skip(1).cloned().collect(),
        Value::Map(m) => m.iter().skip(1).map(map_entry).collect(),
        Value::Str(s) => s.chars().skip(1).map(Value::Char).collect(),
        _ => vec![],
    };
    Value::List(List::from_vec(items))
}

/// A list of `x` followed by the items of `coll`.
fn cons(x: Value, coll: &Value) -> Value {
    match coll {
        Value::LazySeq(_) | Value::Cons(_) => clojure_value::cons_cell(x, coll.clone()),
        Value::List(l) => Value::List(List::cons(x, l.clone())),
        Value::Nil => Value::List(List::cons(x, List::empty())),
        other => {
            let mut items = vec![x];
            if let Some(rest) = seq_items_opt(other) {
                items.extend(rest);
            }
            Value::List(List::from_vec(items))
        }
    }
}

/// Adds `x` at the list front, vector end, set (if absent) or map (entry or map).
fn conj(coll: Value, x: Value) -> Value {
    match coll {
        Value::LazySeq(_) | Value::Cons(_) => clojure_value::cons_cell(x, coll),
        Value::Nil => Value::List(List::cons(x, List::empty())),
        Value::List(l) => Value::List(List::cons(x, l)),
        Value::Vector(v) => {
            let mut nv = v.as_ref().clone();
            nv.push(x);
            Value::Vector(Rc::new(nv))
        }
        Value::Set(s) => {
            let mut ns = s.as_ref().clone();
            if !ns.contains(&x) {
                ns.push(x);
            }
            Value::Set(Rc::new(in_hash_order(ns)))
        }
        Value::Map(m) => {
            // Bootstrap map conj accepts a [key value] vector or another map.
            let mut nm = m.as_ref().clone();
            match &x {
                Value::Vector(kv) if kv.len() == 2 => {
                    assoc_into(&mut nm, kv[0].clone(), kv[1].clone())
                }
                Value::Map(other) => {
                    for (k, v) in other.iter() {
                        assoc_into(&mut nm, k.clone(), v.clone());
                    }
                }
                _ => {}
            }
            Value::Map(Rc::new(nm))
        }
        other => other,
    }
}

/// Item `idx` of a vector, list or string, else `default` or an error.
fn nth(v: &Value, idx: i64, default: Option<Value>) -> Result<Value, String> {
    if idx < 0 {
        return default.ok_or_else(|| "nth: índice fora dos limites".into());
    }
    let i = idx as usize;
    let got = match v {
        Value::Vector(v) => v.get(i).cloned(),
        Value::List(l) => l.iter().nth(i).cloned(),
        Value::Str(s) => s.chars().nth(i).map(Value::Char),
        _ => None,
    };
    got.or(default)
        .ok_or_else(|| "nth: índice fora dos limites".into())
}

/// Performs bootstrap lookup by map key, vector index, or set member.
pub(crate) fn get(coll: &Value, key: &Value) -> Value {
    match coll {
        Value::Map(m) => m
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or(Value::Nil),
        Value::Vector(v) => match key {
            Value::Int(i) if *i >= 0 => v.get(*i as usize).cloned().unwrap_or(Value::Nil),
            _ => Value::Nil,
        },
        Value::Set(s) => {
            if s.contains(key) {
                key.clone()
            } else {
                Value::Nil
            }
        }
        _ => Value::Nil,
    }
}

/// `(dissoc m & ks)`: `m` without the keys `ks`; nil stays nil.
fn dissoc(a: &[Value]) -> Result<Value, String> {
    let Some((map, keys)) = a.split_first() else {
        return Err("dissoc requer ao menos o mapa".into());
    };
    match map {
        Value::Nil => Ok(Value::Nil),
        Value::Map(pairs) => Ok(Value::Map(Rc::new(
            pairs
                .iter()
                .filter(|(k, _)| !keys.contains(k))
                .cloned()
                .collect(),
        ))),
        other => Err(format!(
            "dissoc: esperava mapa, recebeu {}",
            other.type_name()
        )),
    }
}

/// Builds a map from alternating keys and values; a later key wins.
///
/// A trailing key without a value is ignored; callers check the length.
pub(crate) fn hash_map_of(items: &[Value]) -> Value {
    let mut pairs: Vec<(Value, Value)> = Vec::new();
    for c in items.chunks_exact(2) {
        assoc_into(&mut pairs, c[0].clone(), c[1].clone());
    }
    Value::Map(Rc::new(pairs))
}

/// Whether `key` is present in a map or set, or is a valid vector index.
pub(crate) fn contains(coll: &Value, key: &Value) -> bool {
    match coll {
        Value::Map(m) => m.iter().any(|(k, _)| k == key),
        Value::Set(s) => s.contains(key),
        Value::Vector(v) => matches!(key, Value::Int(i) if *i >= 0 && (*i as usize) < v.len()),
        _ => false,
    }
}

/// Replaces the value of `k`, or appends the pair.
fn assoc_into(pairs: &mut Vec<(Value, Value)>, k: Value, v: Value) {
    if let Some(slot) = pairs.iter_mut().find(|(pk, _)| *pk == k) {
        slot.1 = v;
    } else {
        pairs.push((k, v));
    }
}

/// `assoc` on a map or nil by key, or on a vector by index up to its count.
fn assoc(a: &[Value]) -> Result<Value, String> {
    match &a[0] {
        Value::Map(_) | Value::Nil => {
            let mut pairs = match &a[0] {
                Value::Map(m) => m.as_ref().clone(),
                _ => Vec::new(),
            };
            for c in a[1..].chunks_exact(2) {
                assoc_into(&mut pairs, c[0].clone(), c[1].clone());
            }
            Ok(Value::Map(Rc::new(pairs)))
        }
        Value::Vector(v) => {
            let mut nv = v.as_ref().clone();
            for c in a[1..].chunks_exact(2) {
                let idx = match &c[0] {
                    Value::Int(i) if *i >= 0 => *i as usize,
                    _ => return Err("assoc em vetor requer índice inteiro válido".into()),
                };
                if idx == nv.len() {
                    nv.push(c[1].clone());
                } else if idx < nv.len() {
                    nv[idx] = c[1].clone();
                } else {
                    return Err("assoc: índice fora dos limites do vetor".into());
                }
            }
            Ok(Value::Vector(Rc::new(nv)))
        }
        other => Err(format!("assoc não suportado em {}", other.type_name())),
    }
}

/// Eager `range` as a list; the infinite form is unsupported.
fn range(a: &[Value]) -> Result<Value, String> {
    let (start, end, step) = match a.len() {
        0 => return Err("range infinito não suportado no bootstrap".into()),
        1 => (0, int_of(&a[0])?, 1),
        2 => (int_of(&a[0])?, int_of(&a[1])?, 1),
        _ => (int_of(&a[0])?, int_of(&a[1])?, int_of(&a[2])?),
    };
    if step == 0 {
        return Err("range: step não pode ser 0".into());
    }
    let mut items = Vec::new();
    let mut i = start;
    while (step > 0 && i < end) || (step < 0 && i > end) {
        items.push(Value::Int(i));
        i += step;
    }
    Ok(Value::List(List::from_vec(items)))
}

/// `v` as an integer.
fn int_of(v: &Value) -> Result<i64, String> {
    match v {
        Value::Int(n) => Ok(*n),
        _ => Err("esperava inteiro".into()),
    }
}

/// Items of a seqable value, or a `não é sequenciável` error.
pub(crate) fn seq_or_err(v: &Value) -> Result<Vec<Value>, String> {
    seq_items_opt(v).ok_or_else(|| format!("não é sequenciável: {}", v.type_name()))
}

/// Items of nil, a list, vector, set, map (its entries) or string; None
/// otherwise.
fn seq_items_opt(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Nil => Some(vec![]),
        Value::List(l) => Some(l.iter().cloned().collect()),
        Value::Vector(v) => Some(v.as_ref().clone()),
        Value::Set(s) => Some(s.as_ref().clone()),
        Value::Map(m) => Some(m.iter().map(map_entry).collect()),
        Value::Str(s) => Some(s.chars().map(Value::Char).collect()),
        _ => None,
    }
}

/// A map entry as the bootstrap represents it: the vector `[key value]`, which
/// `key`, `val` and destructuring read as the JVM's `MapEntry`.
fn map_entry((key, value): &(Value, Value)) -> Value {
    Value::Vector(Rc::new(vec![key.clone(), value.clone()]))
}

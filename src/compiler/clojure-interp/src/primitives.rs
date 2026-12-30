//! Rust primitives installed into the bootstrap `clojure.core`.
//!
//! This module owns operations that require host arithmetic, collection access,
//! printing, or constructors. Higher-level functions are evaluated from
//! `core.clj`. Primitive errors are Portuguese strings; the interpreter adds the
//! source call-site when it converts them to `EvalError`.

use crate::Interp;
use clojure_value::{pr_str, print_str, utf16, List, NativeFn, PMap, PSet, PVec, Value};
use std::rc::Rc;

#[path = "primitives/big_integers.rs"]
mod big_integers;
#[path = "primitives/bits.rs"]
mod bits;
#[path = "primitives/byte_arrays.rs"]
mod byte_arrays;
#[path = "primitives/byte_streams.rs"]
mod byte_streams;
#[path = "primitives/char_readers.rs"]
mod char_readers;
#[path = "primitives/class_codes.rs"]
mod class_codes;
#[path = "primitives/collections.rs"]
mod collections;
#[path = "primitives/decimal_text.rs"]
mod decimal_text;
#[path = "primitives/files.rs"]
mod files;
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
#[path = "primitives/queues.rs"]
mod queues;
#[path = "primitives/reader_forms.rs"]
mod reader_forms;
#[path = "primitives/runtime_math.rs"]
mod runtime_math;
#[path = "primitives/runtime_regex.rs"]
mod runtime_regex;
#[path = "primitives/runtime_strings.rs"]
mod runtime_strings;
#[path = "primitives/string_builders.rs"]
mod string_builders;
#[path = "primitives/symbols.rs"]
mod symbols;
#[path = "primitives/transients.rs"]
mod transients;
#[path = "primitives/uuids.rs"]
mod uuids;

pub(crate) use clojure_value::in_hash_order;
pub(crate) use collections::identical;
use numbers::{as_num, to_f, Num};
pub(crate) use ordering::compare_values;
use queues::{queue_items, queue_of};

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
    decimal_text::install(it);
    partition::install(it);
    collections::install(it);
    host_objects::install(it);
    byte_arrays::install(it);
    queues::install(it);
    runtime_strings::install(it);
    string_builders::install(it);
    runtime_regex::install(it);
    uuids::install(it);
    big_integers::install(it);
    class_codes::install(it);
    char_readers::install(it);
    byte_streams::install(it);
    reader_forms::install(it);
    files::install(it);
    runtime_math::install(it);
    ordering::install(it);

    // -- Comparison -------------------------------------------------------
    // With metadata: a record equals only a record of its class (#1267).
    install_element_fn(it, "=", |a| Ok(Value::Bool(all_eq(a))));
    install_element_fn(it, "not=", |a| Ok(Value::Bool(!all_eq(a))));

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
    install_fn(it, "even?", |a| Ok(Value::Bool(!is_odd(one(a)?)?)));
    install_fn(it, "odd?", |a| Ok(Value::Bool(is_odd(one(a)?)?)));
    // A boxed Byte or BigInteger is a number too (#1359).
    install_fn(it, "number?", |a| Ok(Value::Bool(as_num(one(a)?).is_ok())));
    install_fn(it, "int?", |a| {
        Ok(Value::Bool(matches!(as_num(one(a)?), Ok(Num::I(_)))))
    });
    // Doubles are the interpreter's only floating-point class (#1259).
    install_fn(it, "float?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Float(_))))
    });
    install_fn(it, "double?", |a| {
        Ok(Value::Bool(matches!(one(a)?, Value::Float(_))))
    });
    // A Long, a BigInt or a boxed Byte or BigInteger (#1200, #1359).
    install_fn(it, "integer?", |a| {
        Ok(Value::Bool(matches!(
            as_num(one(a)?),
            Ok(Num::I(_) | Num::B(_))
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
    // With metadata, so a record prints as one (#1267).
    install_element_fn(it, "str", |a| {
        let mut s = String::new();
        for v in a {
            match v {
                Value::Nil => {}
                Value::Regex(pattern) => s.push_str(pattern),
                Value::Float(x) => s.push_str(&clojure_value::double_str_text(*x)),
                _ => s.push_str(&clojure_value::str_text(v)),
            }
        }
        Ok(Value::str(utf16::joined(&s)))
    });
    install_element_fn(it, "pr-str", |a| {
        Ok(Value::str(
            a.iter().map(pr_str).collect::<Vec<_>>().join(" "),
        ))
    });
    install_element_fn(it, "print-str", |a| {
        Ok(Value::str(
            a.iter().map(print_str).collect::<Vec<_>>().join(" "),
        ))
    });

    // -- Collection constructors -----------------------------------------
    install_element_fn(it, "list", |a| Ok(Value::List(List::from_vec(a.to_vec()))));
    install_element_fn(it, "vector", |a| {
        Ok(Value::Vector(clojure_value::PVec::from(a.to_vec())))
    });
    install_fn(it, "vec", |a| {
        Ok(Value::Vector(clojure_value::PVec::from(seq_or_err(one(
            a,
        )?)?)))
    });
    // `seq`/`concat` build the list values that syntax-quote output evaluates to.
    // A non-empty list is its own seq, shared in O(1), as on the JVM.
    install_fn(it, "seq", |a| {
        if let Value::List(list) = one(a)?.unmeta() {
            return Ok(match list.count() {
                0 => Value::Nil,
                _ => Value::List(Rc::clone(list)),
            });
        }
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
    // The map and set constructors and `assoc` keep the metadata of the
    // items they store, so a record value stays one (#1267).
    install_element_fn(it, "hash-set", |a| {
        Ok(Value::Set(a.iter().cloned().collect::<PSet>()))
    });
    // `hash-map` always builds a hash map and `array-map` an array map of any
    // size, as on the JVM (#1279).
    install_element_fn(it, "hash-map", |a| {
        if a.len() % 2 != 0 {
            return Err("hash-map requer número par de argumentos".into());
        }
        Ok(Value::Map(PMap::hashed(pairs_of(a))))
    });
    install_element_fn(it, "array-map", |a| {
        if a.len() % 2 != 0 {
            return Err("array-map requer número par de argumentos".into());
        }
        Ok(Value::Map(PMap::array(pairs_of(a))))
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
    let counter = it.gensym.clone();
    install_fn(it, "__cljn-gensym-next", move |a| {
        crate::gensym::gensym_next(&counter, a)
    });

    // -- Collection access ------------------------------------------------
    install_fn(it, "first", |a| Ok(first(one(a)?)));
    install_fn(it, "rest", |a| Ok(rest(one(a)?)));
    // `next` and `cons` reject a value that is not seqable, which the JVM's
    // `RT.seq` rejects with an IllegalArgumentException (#1521).
    install_fn(it, "next", |a| {
        let r = rest(crate::native_errors::seqable(one(a)?, "next")?);
        Ok(if is_empty(&r) { Value::Nil } else { r })
    });
    // `cons` and `conj` keep the metadata of the items they add, as a
    // macro's annotated symbol inside a syntax-quoted list needs (#1199).
    install_element_fn(it, "cons", |a| {
        two(a)?;
        Ok(cons(
            a[0].clone(),
            crate::native_errors::seqable(a[1].unmeta(), "cons")?,
        ))
    });
    // `(conj)` is `[]`, the init a transducing `conj` step needs (#1350).
    install_element_fn(it, "conj", |a| {
        if a.is_empty() {
            return Ok(Value::Vector(Default::default()));
        }
        let mut coll = a[0].unmeta().clone();
        for x in &a[1..] {
            coll = conj(coll, x.clone())?;
        }
        Ok(coll)
    });
    install_fn(it, "count", |a| match one(a)? {
        v if is_uncounted(v) => Err(format!("count: tipo sem contagem: {}", v.type_name())),
        v => Ok(Value::Int(count(v) as i64)),
    });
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
    install_element_fn(it, "assoc", |a| {
        if a.len() < 3 || a.len() % 2 == 0 {
            return Err("assoc requer coleção e pares chave/valor".into());
        }
        let mut args = a.to_vec();
        args[0] = a[0].unmeta().clone();
        assoc(&args)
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
/// Whether integer `v`, a long or a BigInt, is odd.
fn is_odd(v: &Value) -> Result<bool, String> {
    match v {
        Value::Int(n) => Ok(n % 2 != 0),
        Value::BigInt(n) => Ok(n % 2 != 0),
        // A java.lang.Byte or BigInteger object is the integer it boxes (#1370).
        Value::Host(object) => match object.boxed_number() {
            Some(n) => is_odd(&n),
            None => Err("esperava inteiro".into()),
        },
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
        other => sequence_items(other).is_some_and(|items| items.is_empty()),
    }
}

/// The items of a queue, of a native array of the compiled core (#1292) or
/// the characters of a string builder, a CharSequence (#1281).
pub(crate) fn sequence_items(value: &Value) -> Option<PVec> {
    queue_items(value)
        .or_else(|| host_objects::array_items(value))
        .or_else(|| string_builders::chars(value))
}

/// The collection a transient holds (#1360).
pub(crate) fn transient_held(value: &Value) -> Option<Value> {
    transients::held(value)
}

/// The items of a native array of the compiled core (#1292).
pub(crate) fn array_items(value: &Value) -> Option<PVec> {
    host_objects::array_items(value)
}

/// The UTF-16 length of a string builder, a CharSequence (#1281).
pub(crate) fn char_sequence_length(value: &Value) -> Option<usize> {
    string_builders::chars(value).map(|chars| chars.len())
}

/// Whether `count` rejects `v`, a scalar the JVM does not count (#1282).
fn is_uncounted(v: &Value) -> bool {
    matches!(
        v,
        Value::Bool(_)
            | Value::Int(_)
            | Value::BigInt(_)
            | Value::Float(_)
            | Value::Char(_)
            | Value::Keyword(_)
            | Value::Symbol(_)
            | Value::Fn(_)
            | Value::Native(_)
    )
}

/// Item count, or character count of a string; 0 for nil and other values.
fn count(v: &Value) -> usize {
    match v {
        Value::Nil => 0,
        Value::List(l) => l.count(),
        Value::Vector(v) => v.len(),
        Value::Set(s) => s.len(),
        Value::Map(m) => m.len(),
        Value::Str(s) => s.unit_count(),
        other => transients::held(other)
            .map(|coll| count(&coll))
            .or_else(|| sequence_items(other).map(|items| items.len()))
            .unwrap_or(0),
    }
}

/// First item of a list, vector, set or string; nil otherwise, maps included.
fn first(v: &Value) -> Value {
    match v {
        Value::List(l) => l.iter().next().cloned().unwrap_or(Value::Nil),
        Value::Vector(v) => v.first().cloned().unwrap_or(Value::Nil),
        Value::Set(s) => s.first().cloned().unwrap_or(Value::Nil),
        Value::Map(m) => m.first().map(map_entry).unwrap_or(Value::Nil),
        Value::Str(s) => s.unit_at(0).map_or(Value::Nil, Value::Char),
        other => sequence_items(other)
            .and_then(|items| items.first().cloned())
            .unwrap_or(Value::Nil),
    }
}

/// The items after the first, as a list; a list's own tail, shared in O(1).
fn rest(v: &Value) -> Value {
    let items: Vec<Value> = match v {
        Value::List(l) => {
            return Value::List(match &**l {
                List::Cons { tail, .. } => Rc::clone(tail),
                List::Empty => List::empty(),
            })
        }
        Value::Vector(v) => v.iter().skip(1).cloned().collect(),
        Value::Set(s) => s.iter().skip(1).cloned().collect(),
        Value::Map(m) => m.iter().skip(1).map(map_entry).collect(),
        Value::Str(s) => utf16::unit_chars(s)
            .into_iter()
            .skip(1)
            .map(Value::Char)
            .collect(),
        other => sequence_items(other)
            .map_or_else(Vec::new, |items| items.iter().skip(1).cloned().collect()),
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
///
/// # Errors
///
/// Fails for a string or scalar `coll`, and for a map given a scalar `x`,
/// which the JVM rejects (#1282).
fn conj(coll: Value, x: Value) -> Result<Value, String> {
    Ok(match coll {
        Value::LazySeq(_) | Value::Cons(_) => clojure_value::cons_cell(x, coll),
        Value::Nil => Value::List(List::cons(x, List::empty())),
        Value::List(l) => Value::List(List::cons(x, l)),
        Value::Vector(v) => Value::Vector(v.push(x)),
        Value::Set(s) => Value::Set(s.insert(x)),
        Value::Map(m) => Value::Map(map_conj(m, &x)?),
        other => match queue_items(&other) {
            Some(items) => queue_of(items.push(x)),
            None if matches!(other, Value::Str(_)) || is_uncounted(&other) => {
                return Err(format!(
                    "conj: coleção não suportada: {}",
                    other.type_name()
                ))
            }
            None => other,
        },
    })
}

/// Map `m` with `x` conjoined: a `[key value]` vector, or the entries of
/// another map or of a record (#1280); nil and other collections add nothing.
///
/// # Errors
///
/// Fails for a scalar `x`, which is not seqable.
fn map_conj(m: clojure_value::PMap, x: &Value) -> Result<clojure_value::PMap, String> {
    Ok(match x.unmeta() {
        Value::Vector(kv) if kv.len() == 2 => m.assoc(kv[0].clone(), kv[1].clone()),
        Value::Map(other) => other
            .iter()
            .fold(m, |m, (k, v)| m.assoc(k.clone(), v.clone())),
        item if is_uncounted(item) => {
            return Err(format!("conj: não é sequenciável: {}", item.type_name()))
        }
        _ => m,
    })
}

/// Item `idx` of a vector, list, string, native array or string builder,
/// else `default` or an error.
fn nth(v: &Value, idx: i64, default: Option<Value>) -> Result<Value, String> {
    if let Some(items) = host_objects::array_items(v).or_else(|| string_builders::chars(v)) {
        return nth(&Value::Vector(items), idx, default);
    }
    if let Some(coll) = transients::held(v) {
        return nth(&coll, idx, default);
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

/// Performs bootstrap lookup by map key, vector, string or native array
/// index, set member, or reader value field ([`host_objects::reader_field`]).
pub(crate) fn get(coll: &Value, key: &Value) -> Value {
    if let Some(items) = host_objects::array_items(coll) {
        return get(&Value::Vector(items), key);
    }
    if let Some(held) = transients::held(coll) {
        return get(&held, key);
    }
    if let Some(field) = host_objects::reader_field(coll, key) {
        return field;
    }
    match coll {
        Value::Map(m) => m.get(key).cloned().unwrap_or(Value::Nil),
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
        // RT.get indexes a String by its chars (#1281).
        Value::Str(text) => match key {
            Value::Int(i) => usize::try_from(*i)
                .ok()
                .and_then(|i| text.unit_at(i))
                .map_or(Value::Nil, Value::Char),
            _ => Value::Nil,
        },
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
        Value::Map(m) => Ok(Value::Map(keys.iter().fold(m.clone(), |m, k| m.dissoc(k)))),
        other => Err(format!(
            "dissoc: esperava mapa, recebeu {}",
            other.type_name()
        )),
    }
}

/// The pairs of alternating keys and values; a trailing key without a value
/// is ignored, as callers check the length.
fn pairs_of(items: &[Value]) -> Vec<(Value, Value)> {
    items
        .chunks_exact(2)
        .map(|c| (c[0].clone(), c[1].clone()))
        .collect()
}

/// Whether `key` is present in a map or set, is a valid vector or native
/// array index, or is a field of a reader value.
pub(crate) fn contains(coll: &Value, key: &Value) -> bool {
    if let Some(items) = host_objects::array_items(coll) {
        return contains(&Value::Vector(items), key);
    }
    if let Some(held) = transients::held(coll) {
        return contains(&held, key);
    }
    if host_objects::reader_field(coll, key).is_some() {
        return true;
    }
    match coll {
        Value::Map(m) => m.contains_key(key),
        Value::Set(s) => s.contains(key),
        Value::Vector(v) => matches!(key, Value::Int(i) if *i >= 0 && (*i as usize) < v.len()),
        _ => false,
    }
}

/// `assoc` on a map or nil by key, or on a vector by index up to its count.
fn assoc(a: &[Value]) -> Result<Value, String> {
    match &a[0] {
        Value::Map(_) | Value::Nil => {
            let map = match &a[0] {
                Value::Map(m) => m.clone(),
                _ => PMap::new(),
            };
            let map = a[1..]
                .chunks_exact(2)
                .fold(map, |m, c| m.assoc(c[0].clone(), c[1].clone()));
            Ok(Value::Map(map))
        }
        Value::Vector(v) => a[1..]
            .chunks_exact(2)
            .try_fold(v.clone(), |v, c| vector_assoc(&v, &c[0], c[1].clone()))
            .map(Value::Vector),
        other => Err(format!("assoc não suportado em {}", other.type_name())),
    }
}

/// `assoc` of `value` at index `key` of `v`, up to its count.
fn vector_assoc(v: &PVec, key: &Value, value: Value) -> Result<PVec, String> {
    let index = match key {
        Value::Int(i) if *i >= 0 => *i as usize,
        _ => return Err("assoc em vetor requer índice inteiro válido".into()),
    };
    if index == v.len() {
        return Ok(v.push(value));
    }
    v.set(index, value)
        .ok_or_else(|| "assoc: índice fora dos limites do vetor".into())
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
        Value::Vector(v) => Some(v.to_vec()),
        Value::Set(s) => Some(s.to_vec()),
        Value::Map(m) => Some(m.iter().map(map_entry).collect()),
        Value::Str(s) => Some(utf16::unit_chars(s).into_iter().map(Value::Char).collect()),
        other => sequence_items(other).map(|items| items.to_vec()),
    }
}

/// A map entry as the bootstrap represents it: the vector `[key value]`, which
/// `key`, `val` and destructuring read as the JVM's `MapEntry`.
fn map_entry((key, value): (&Value, &Value)) -> Value {
    Value::Vector(PVec::from(vec![key.clone(), value.clone()]))
}

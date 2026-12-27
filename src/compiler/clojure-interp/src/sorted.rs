//! Sorted maps and sets in the bootstrap interpreter (#1392).
//!
//! `sorted-map`, `sorted-set`, `sorted?` and the compiled core's
//! `__cljn-sorted-empty-by` and `__cljn-sorted-comparator` build and read the
//! sorted form of [`PMap`] and [`PSet`] ([`clojure_value::Items`]), so
//! `sorted-map-by` and `sorted-set-by` come from the compiled core
//! unchanged. Such a collection is a map or a set to every other native: it
//! prints, hashes, compares and iterates in key order.
//!
//! The collection natives that search keys (`assoc`, `dissoc`, `conj`,
//! `disj`, `get`, `contains?`) reach [`Interp::sorted_native`] first, which
//! orders by the collection's comparator, as `clojure.lang.AFunction.compare`
//! reads its result, or by `compare`. A comparison that fails, such as
//! `compare` of a number and a keyword, is the operation's error, where the
//! JVM throws ClassCastException.

mod range;

use crate::expansion_state::keep_collection_meta;
use crate::primitives::compare_values;
use crate::{Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_value::{Items, NativeFn, Order, PMap, PSet, Value};
use std::cmp::Ordering;

/// The natives that [`Interp::sorted_native`] runs for a sorted collection.
const SORTED_NATIVES: [&str; 6] = ["assoc", "dissoc", "conj", "disj", "get", "contains?"];

/// `compare` as a total order, or `None` for values it cannot order.
fn natural(a: &Value, b: &Value) -> Option<Ordering> {
    compare_values(a, b).ok().map(|n| n.cmp(&0))
}

/// The order of `comparator`, a function, or the natural order for `nil`.
fn order_of(comparator: Value) -> Order {
    Order {
        comparator,
        natural,
    }
}

/// `compare` of `a` and `b` as an ordering, failing as `compare` does.
fn compare_naturally(a: &Value, b: &Value) -> Result<Ordering, String> {
    compare_values(a, b).map(|n| n.cmp(&0))
}

/// A sorted collection, unwrapped from its value.
enum Sorted {
    /// The pairs of a sorted map.
    Map(Items<(Value, Value)>),
    /// The members of a sorted set.
    Set(Items<Value>),
}

impl Sorted {
    /// The sorted collection `value` is, or `None` for any other value.
    fn of(value: &Value) -> Option<Sorted> {
        match value.unmeta() {
            Value::Map(map) => map.sorted_pairs().cloned().map(Sorted::Map),
            Value::Set(set) => set.sorted_items().cloned().map(Sorted::Set),
            _ => None,
        }
    }

    /// The collection's order.
    fn order(&self) -> &Order {
        match self {
            Sorted::Map(pairs) => pairs.order(),
            Sorted::Set(items) => items.order(),
        }
    }
}

/// Defines native `name` in `it`.
fn install_fn(
    it: &mut Interp,
    name: &'static str,
    f: impl Fn(&[Value]) -> Result<Value, String> + 'static,
) {
    it.define(name, Value::Native(NativeFn::new(name, f)));
}

/// Installs `sorted-map`, `sorted-set`, `sorted?` and the compiled core's
/// `__cljn-sorted-empty-by` and `__cljn-sorted-comparator`.
pub(crate) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-sorted-range", |_| {
        Err("sorted-range: argumentos inválidos".into())
    });
    install_fn(it, "sorted-map", sorted_map);
    install_fn(it, "sorted-set", |items| {
        let empty = PSet::sorted(order_of(Value::Nil));
        items.iter().try_fold(Value::Set(empty), |set, item| {
            set_conj(&set, item, compare_naturally)
        })
    });
    install_fn(it, "sorted?", |args| match args {
        [value] => Ok(Value::Bool(Sorted::of(value).is_some())),
        _ => Err("sorted? requer 1 argumento".into()),
    });
    install_fn(it, "__cljn-sorted-empty-by", |args| match args {
        [kind, comparator] => empty_by(kind, comparator),
        _ => Err("__cljn-sorted-empty-by requer 2 argumentos".into()),
    });
    install_fn(it, "__cljn-sorted-comparator", |args| match args {
        [coll] => Ok(Sorted::of(coll).map_or(Value::Nil, |s| s.order().comparator.clone())),
        _ => Err("__cljn-sorted-comparator requer 1 argumento".into()),
    });
}

/// `sorted-map` of the alternating keys and values `args`, in natural order.
///
/// # Errors
///
/// Fails for a key without a value, as the JVM's IllegalArgumentException,
/// and for keys `compare` cannot order.
fn sorted_map(args: &[Value]) -> Result<Value, String> {
    if let [.., key] = args {
        if args.len() % 2 == 1 {
            let key = clojure_value::pr_str(key);
            return Err(format!("No value supplied for key: {key}"));
        }
    }
    sorted_map_with(args, compare_naturally)
}

/// Build the map by comparing each key against the keys already inserted.
fn sorted_map_with<X>(
    args: &[Value],
    mut compare: impl FnMut(&Value, &Value) -> Result<Ordering, X>,
) -> Result<Value, X> {
    let empty = Value::Map(PMap::sorted(order_of(Value::Nil)));
    args.chunks_exact(2).try_fold(empty, |map, pair| {
        map_assoc(&map, &pair[0], &pair[1], &mut compare)
    })
}

/// `__cljn-sorted-empty-by`: an empty sorted map (`kind` 0) or set (1) in the
/// order of `comparator`, or, when `kind` is a sorted collection, an empty
/// one of its kind and order, as `cljn_sorted_empty_by` builds it.
///
/// # Errors
///
/// Fails for another `kind`.
fn empty_by(kind: &Value, comparator: &Value) -> Result<Value, String> {
    if let Some(sorted) = Sorted::of(kind) {
        let order = sorted.order().clone();
        return Ok(match sorted {
            Sorted::Map(_) => Value::Map(PMap::sorted(order)),
            Sorted::Set(_) => Value::Set(PSet::sorted(order)),
        });
    }
    let order = order_of(comparator.clone());
    match kind {
        Value::Int(0) => Ok(Value::Map(PMap::sorted(order))),
        Value::Int(1) => Ok(Value::Set(PSet::sorted(order))),
        _ => Err("sorted-by: tipo de coleção ordenada inválido".into()),
    }
}

/// The sorted map `map` with `key` mapped to `value`, searched by `compare`.
fn map_assoc<X>(
    map: &Value,
    key: &Value,
    value: &Value,
    compare: impl FnMut(&Value, &Value) -> Result<Ordering, X>,
) -> Result<Value, X> {
    let Some(Sorted::Map(pairs)) = Sorted::of(map) else {
        return Ok(map.clone());
    };
    let position = pairs.search_with(key, compare)?;
    let pairs = pairs.put(position, (key.clone(), value.clone()));
    Ok(Value::Map(PMap::from_sorted(pairs)))
}

/// The sorted set `set` with `item`, searched by `compare`; an equal member
/// stays.
fn set_conj<X>(
    set: &Value,
    item: &Value,
    compare: impl FnMut(&Value, &Value) -> Result<Ordering, X>,
) -> Result<Value, X> {
    let Some(Sorted::Set(items)) = Sorted::of(set) else {
        return Ok(set.clone());
    };
    Ok(match items.search_with(item, compare)? {
        Ok(_) => set.clone(),
        position => Value::Set(PSet::from_sorted(items.put(position, item.clone()))),
    })
}

impl Interp {
    /// The result of collection native `name` on `args` when its first
    /// argument is a sorted collection (see the module documentation), or
    /// `None` to run the native.
    ///
    /// # Errors
    ///
    /// Returns a comparison failure, or the failure of the comparator.
    pub(crate) fn sorted_native(
        &mut self,
        name: &str,
        args: &[Value],
        span: Option<Span>,
    ) -> Option<E> {
        if name == "__cljn-sorted-range" {
            return Some(self.sorted_range(args, span));
        }
        if !SORTED_NATIVES.contains(&name) {
            return None;
        }
        let first = args.first()?;
        let sorted = Sorted::of(first)?;
        let order = sorted.order().clone();
        let result = self.run_sorted(name, &order, first.unmeta(), &args[1..], span);
        Some(result.and_then(|value| {
            keep_collection_meta(name, first, value).map_err(|msg| EvalError { msg, span }.into())
        }))
    }

    /// Insert constructor arguments using the same checked comparison as assoc.
    /// Odd map arguments fall through to the native's arity diagnostic.
    pub(crate) fn sorted_constructor(
        &mut self,
        name: &str,
        args: &[Value],
        span: Option<Span>,
    ) -> Option<E> {
        if name != "sorted-set" && !(name == "sorted-map" && args.len().is_multiple_of(2)) {
            return None;
        }
        let order = order_of(Value::Nil);
        let mut compare = |a: &Value, b: &Value| self.compare_in(&order, a, b, span);
        if name == "sorted-map" {
            return Some(sorted_map_with(args, compare));
        }
        let empty = Value::Set(PSet::sorted(order_of(Value::Nil)));
        Some(
            args.iter()
                .try_fold(empty, |set, item| set_conj(&set, item, &mut compare)),
        )
    }

    /// Runs sorted native `name` on `coll`, ordered by `order`, and `rest`.
    fn run_sorted(
        &mut self,
        name: &str,
        order: &Order,
        coll: &Value,
        rest: &[Value],
        span: Option<Span>,
    ) -> E {
        let mut compare = |a: &Value, b: &Value| self.compare_in(order, a, b, span);
        match name {
            "assoc" => assoc_pairs(coll, rest, &mut compare),
            "dissoc" => rest
                .iter()
                .try_fold(coll.clone(), |c, k| remove_key(&c, k, &mut compare)),
            "disj" => rest
                .iter()
                .try_fold(coll.clone(), |c, k| remove_key(&c, k, &mut compare)),
            "conj" => rest
                .iter()
                .try_fold(coll.clone(), |c, x| conj_item(&c, x, &mut compare, span)),
            "get" => lookup(coll, rest, &mut compare),
            _ => contains(coll, rest, &mut compare),
        }
    }

    /// The order of `a` and `b` under `order`: `compare` without a
    /// comparator; otherwise the comparator's result, as
    /// `clojure.lang.AFunction.compare` reads it: true means `a` first, false
    /// or nil asks `(cmp b a)`, true then meaning `b` first and anything else
    /// equality, and a number gives the order by its sign.
    ///
    /// # Errors
    ///
    /// Returns the failure of `compare` or of the comparator.
    fn compare_in(
        &mut self,
        order: &Order,
        a: &Value,
        b: &Value,
        span: Option<Span>,
    ) -> Result<Ordering, Control> {
        let failed = |msg| Control::from(EvalError { msg, span });
        if !order.has_comparator() {
            return compare_naturally(a, b).map_err(|msg| {
                self.native_failure("compare", &[a.clone(), b.clone()], EvalError { msg, span })
            });
        }
        let comparator = &order.comparator;
        match self.invoke(comparator, vec![a.clone(), b.clone()], span)? {
            Value::Bool(true) => Ok(Ordering::Less),
            Value::Bool(false) | Value::Nil => {
                let reverse = self.invoke(comparator, vec![b.clone(), a.clone()], span)?;
                Ok(if reverse.is_truthy() {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                })
            }
            number => compare_naturally(&number, &Value::Int(0)).map_err(failed),
        }
    }
}

/// The comparison of two keys, by the collection's order.
type Compare<'a> = dyn FnMut(&Value, &Value) -> Result<Ordering, Control> + 'a;

/// `assoc` of the alternating keys and values `rest` into sorted map `coll`.
fn assoc_pairs(coll: &Value, rest: &[Value], compare: &mut Compare<'_>) -> E {
    if rest.is_empty() || rest.len() % 2 == 1 {
        let msg = "assoc requer coleção e pares chave/valor".to_string();
        return Err(EvalError { msg, span: None }.into());
    }
    rest.chunks_exact(2).try_fold(coll.clone(), |map, pair| {
        map_assoc(&map, &pair[0], &pair[1], &mut *compare)
    })
}

/// Sorted `coll` without the key or member `key`.
fn remove_key(coll: &Value, key: &Value, compare: &mut Compare<'_>) -> E {
    Ok(match Sorted::of(coll) {
        Some(Sorted::Map(pairs)) => match pairs.search_with(key, compare)? {
            Ok(index) => Value::Map(PMap::from_sorted(pairs.remove(index))),
            Err(_) => coll.clone(),
        },
        Some(Sorted::Set(items)) => match items.search_with(key, compare)? {
            Ok(index) => Value::Set(PSet::from_sorted(items.remove(index))),
            Err(_) => coll.clone(),
        },
        None => coll.clone(),
    })
}

/// `conj` of `x` onto sorted `coll`: a member of a set, or a `[key value]`
/// vector or the pairs of a map onto a map.
fn conj_item(coll: &Value, x: &Value, compare: &mut Compare<'_>, span: Option<Span>) -> E {
    if matches!(Sorted::of(coll), Some(Sorted::Set(_))) {
        return set_conj(coll, x, compare);
    }
    match x.unmeta() {
        Value::Vector(entry) if entry.len() == 2 => map_assoc(coll, &entry[0], &entry[1], compare),
        Value::Map(pairs) => pairs.iter().try_fold(coll.clone(), |map, (k, v)| {
            map_assoc(&map, k, v, &mut *compare)
        }),
        Value::Nil => Ok(coll.clone()),
        other => {
            let msg = format!("conj: entrada de mapa inválida: {}", other.type_name());
            Err(EvalError { msg, span }.into())
        }
    }
}

/// `get` of `rest`, a key and an optional default, from sorted `coll`: a
/// map's value or a set's stored member.
fn lookup(coll: &Value, rest: &[Value], compare: &mut Compare<'_>) -> E {
    let (key, default) = match rest {
        [key] => (key, Value::Nil),
        [key, default] => (key, default.clone()),
        _ => {
            let msg = "get requer 2 ou 3 argumentos".to_string();
            return Err(EvalError { msg, span: None }.into());
        }
    };
    Ok(match Sorted::of(coll) {
        Some(Sorted::Map(pairs)) => match pairs.search_with(key, compare)? {
            Ok(index) => pairs.as_slice()[index].1.clone(),
            Err(_) => default,
        },
        Some(Sorted::Set(items)) => match items.search_with(key, compare)? {
            Ok(index) => items.as_slice()[index].clone(),
            Err(_) => default,
        },
        None => default,
    })
}

/// `contains?` of the key in `rest` in sorted `coll`.
fn contains(coll: &Value, rest: &[Value], compare: &mut Compare<'_>) -> E {
    let [key] = rest else {
        let msg = "contains? requer 2 argumentos".to_string();
        return Err(EvalError { msg, span: None }.into());
    };
    let found = match Sorted::of(coll) {
        Some(Sorted::Map(pairs)) => pairs.search_with(key, compare)?.is_ok(),
        Some(Sorted::Set(items)) => items.search_with(key, compare)?.is_ok(),
        None => false,
    };
    Ok(Value::Bool(found))
}

#[cfg(test)]
#[path = "../tests/unit/sorted/mod.rs"]
mod tests;

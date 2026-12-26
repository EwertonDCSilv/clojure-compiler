//! Persistent maps and sets of the bootstrap interpreter (#1279).
//!
//! [`PMap`] has the two forms of the JVM and of the C runtime
//! (`42_hash_maps.c`): an array map of at most [`ARRAY_MAP_MAX`] pairs in
//! insertion order, and a hash map over the [`Hamt`] in hash order. A map
//! literal or an `assoc` past [`ARRAY_MAP_MAX`] pairs gives a hash map, which
//! stays one when keys are removed; `hash-map` always gives one. [`PSet`] is
//! hashed, as `PersistentHashSet`. Both also have the sorted form of
//! `sorted-map` and `sorted-set` (#1392, [`crate::sorted`]). All iterate in
//! the order the compiled program prints them.

use crate::hamt::{self, Hamt};
use crate::sorted::{Items, Order};
use crate::Value;
use std::fmt;
use std::rc::Rc;

/// The most pairs an array map holds, as `PersistentArrayMap` and
/// `MAP_ARRAY_MAX` of the C runtime.
pub const ARRAY_MAP_MAX: usize = 8;

/// An immutable map with structural sharing.
#[derive(Clone)]
pub struct PMap(Repr);

/// The two forms of a [`PMap`].
#[derive(Clone)]
enum Repr {
    /// Pairs in insertion order, at most [`ARRAY_MAP_MAX`] unless built by
    /// `array-map`.
    Array(Rc<Vec<(Value, Value)>>),
    /// A hash trie.
    Hash(Hamt),
    /// Pairs ascending by key, as `sorted-map` builds them.
    Sorted(Items<(Value, Value)>),
}

impl Default for PMap {
    fn default() -> Self {
        PMap::new()
    }
}

impl PMap {
    /// The empty array map.
    pub fn new() -> PMap {
        PMap(Repr::Array(Rc::new(Vec::new())))
    }

    /// The map a literal builds from distinct-key `pairs`: an array map up
    /// to [`ARRAY_MAP_MAX`] pairs, else a hash map. A repeated key keeps its
    /// first place and its last value.
    pub fn from_pairs(pairs: Vec<(Value, Value)>) -> PMap {
        if pairs.len() <= ARRAY_MAP_MAX {
            return PMap::array(pairs);
        }
        PMap::hashed(pairs)
    }

    /// The hash map of `pairs`, as `hash-map` builds it.
    pub fn hashed(pairs: Vec<(Value, Value)>) -> PMap {
        let trie = pairs
            .into_iter()
            .fold(Hamt::default(), |trie, (k, v)| trie.assoc(k, v));
        PMap(Repr::Hash(trie))
    }

    /// The array map of `pairs` in order, of any size, as `array-map` builds
    /// it; a repeated key keeps its first place and its last value.
    pub fn array(pairs: Vec<(Value, Value)>) -> PMap {
        let mut kept: Vec<(Value, Value)> = Vec::with_capacity(pairs.len());
        for (key, value) in pairs {
            match kept.iter_mut().find(|(k, _)| *k == key) {
                Some(pair) => pair.1 = value,
                None => kept.push((key, value)),
            }
        }
        PMap(Repr::Array(Rc::new(kept)))
    }

    /// The number of pairs.
    pub fn len(&self) -> usize {
        match &self.0 {
            Repr::Array(pairs) => pairs.len(),
            Repr::Hash(trie) => trie.len(),
            Repr::Sorted(pairs) => pairs.len(),
        }
    }

    /// The empty sorted map in `order`, as `sorted-map-by` starts it.
    pub fn sorted(order: Order) -> PMap {
        PMap(Repr::Sorted(Items::empty(order)))
    }

    /// The pairs of a sorted map, or `None` for a map of another form.
    pub fn sorted_pairs(&self) -> Option<&Items<(Value, Value)>> {
        match &self.0 {
            Repr::Sorted(pairs) => Some(pairs),
            _ => None,
        }
    }

    /// The sorted map of `pairs`.
    pub fn from_sorted(pairs: Items<(Value, Value)>) -> PMap {
        PMap(Repr::Sorted(pairs))
    }

    /// Whether the map has no pairs.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the map is a hash map rather than an array map.
    pub fn is_hashed(&self) -> bool {
        matches!(self.0, Repr::Hash(_))
    }

    /// The value of `key`, if present.
    pub fn get(&self, key: &Value) -> Option<&Value> {
        self.entry(key).map(|(_, v)| v)
    }

    /// The stored key equal to `key` and its value, if present.
    pub fn entry(&self, key: &Value) -> Option<(&Value, &Value)> {
        match &self.0 {
            Repr::Array(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(k, v)| (k, v)),
            Repr::Hash(trie) => trie.entry(key),
            Repr::Sorted(pairs) => pairs.get(key).map(|(k, v)| (k, v)),
        }
    }

    /// Whether `key` is present.
    pub fn contains_key(&self, key: &Value) -> bool {
        self.get(key).is_some()
    }

    /// `assoc`: the map with `key` mapped to `value`. An existing key keeps
    /// its place; a new key past [`ARRAY_MAP_MAX`] pairs makes a hash map.
    pub fn assoc(&self, key: Value, value: Value) -> PMap {
        match &self.0 {
            Repr::Array(pairs) => array_assoc(pairs, key, value),
            Repr::Hash(trie) => PMap(Repr::Hash(trie.assoc(key, value))),
            Repr::Sorted(pairs) => PMap(Repr::Sorted(pairs.insert((key, value)))),
        }
    }

    /// `dissoc`: the map without `key`; a hash map stays one.
    pub fn dissoc(&self, key: &Value) -> PMap {
        match &self.0 {
            Repr::Array(pairs) => {
                let kept = pairs.iter().filter(|(k, _)| k != key).cloned().collect();
                PMap(Repr::Array(Rc::new(kept)))
            }
            Repr::Hash(trie) => PMap(Repr::Hash(trie.dissoc(key))),
            Repr::Sorted(pairs) => PMap(Repr::Sorted(pairs.without(key))),
        }
    }

    /// The pairs in iteration order.
    pub fn iter(&self) -> MapIter<'_> {
        match &self.0 {
            Repr::Array(pairs) => MapIter(Walk::Array(pairs.iter())),
            Repr::Hash(trie) => MapIter(Walk::Hash(trie.iter())),
            Repr::Sorted(pairs) => MapIter(Walk::Array(pairs.items.iter())),
        }
    }

    /// The keys in iteration order.
    pub fn keys(&self) -> impl Iterator<Item = &Value> {
        self.iter().map(|(k, _)| k)
    }

    /// The values in iteration order.
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.iter().map(|(_, v)| v)
    }

    /// The first pair in iteration order.
    pub fn first(&self) -> Option<(&Value, &Value)> {
        self.iter().next()
    }

    /// The pairs as a new `Vec`, in iteration order.
    pub fn to_vec(&self) -> Vec<(Value, Value)> {
        self.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// The empty map of the same form, as `empty` returns it.
    pub fn empty_like(&self) -> PMap {
        match &self.0 {
            Repr::Array(_) => PMap::new(),
            Repr::Hash(_) => PMap(Repr::Hash(Hamt::default())),
            Repr::Sorted(pairs) => PMap(Repr::Sorted(pairs.empty_like())),
        }
    }

    /// The addresses of the shared storage, as [`crate::PVec::identity`].
    pub fn identity(&self) -> (usize, usize) {
        match &self.0 {
            Repr::Array(pairs) => (Rc::as_ptr(pairs) as usize, 0),
            Repr::Hash(trie) => trie.identity(),
            Repr::Sorted(pairs) => (Rc::as_ptr(&pairs.items) as usize, 1),
        }
    }

    /// Whether `self` and `other` are the same allocation.
    pub fn ptr_eq(&self, other: &PMap) -> bool {
        match (&self.0, &other.0) {
            (Repr::Array(a), Repr::Array(b)) => Rc::ptr_eq(a, b),
            (Repr::Hash(a), Repr::Hash(b)) => a.ptr_eq(b),
            (Repr::Sorted(a), Repr::Sorted(b)) => Rc::ptr_eq(&a.items, &b.items),
            _ => false,
        }
    }
}

/// An array map's `pairs` with `key` mapped to `value`: in place for an
/// existing key, appended below [`ARRAY_MAP_MAX`] pairs, else a hash map.
fn array_assoc(pairs: &[(Value, Value)], key: Value, value: Value) -> PMap {
    let mut pairs = pairs.to_vec();
    if let Some(pair) = pairs.iter_mut().find(|(k, _)| *k == key) {
        pair.1 = value;
        return PMap(Repr::Array(Rc::new(pairs)));
    }
    pairs.push((key, value));
    if pairs.len() > ARRAY_MAP_MAX {
        return PMap::hashed(pairs);
    }
    PMap(Repr::Array(Rc::new(pairs)))
}

/// The iterator of [`PMap::iter`], over `(key, value)` references.
#[derive(Clone)]
pub struct MapIter<'a>(Walk<'a>);

/// The walk of one map representation.
#[derive(Clone)]
enum Walk<'a> {
    /// Over an array map's pairs.
    Array(std::slice::Iter<'a, (Value, Value)>),
    /// Over a hash map's trie.
    Hash(hamt::Iter<'a>),
}

impl<'a> Iterator for MapIter<'a> {
    type Item = (&'a Value, &'a Value);

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.0 {
            Walk::Array(pairs) => pairs.next().map(|(k, v)| (k, v)),
            Walk::Hash(trie) => trie.next(),
        }
    }
}

impl FromIterator<(Value, Value)> for PMap {
    /// Associates the pairs in order into an empty map, as `into {}` does.
    fn from_iter<I: IntoIterator<Item = (Value, Value)>>(pairs: I) -> PMap {
        pairs
            .into_iter()
            .fold(PMap::new(), |map, (k, v)| map.assoc(k, v))
    }
}

impl fmt::Debug for PMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

/// An immutable set: hashed, in the JVM's iteration order, or sorted.
#[derive(Clone)]
pub struct PSet(SetRepr);

/// The two forms of a [`PSet`].
#[derive(Clone)]
enum SetRepr {
    /// A hash trie whose keys are the members.
    Hash(Hamt),
    /// Members ascending, as `sorted-set` builds them.
    Sorted(Items<Value>),
}

impl Default for PSet {
    fn default() -> Self {
        PSet::new()
    }
}

impl PSet {
    /// The empty set.
    pub fn new() -> PSet {
        PSet(SetRepr::Hash(Hamt::default()))
    }

    /// The empty sorted set in `order`, as `sorted-set-by` starts it.
    pub fn sorted(order: Order) -> PSet {
        PSet(SetRepr::Sorted(Items::empty(order)))
    }

    /// The members of a sorted set, or `None` for a hashed set.
    pub fn sorted_items(&self) -> Option<&Items<Value>> {
        match &self.0 {
            SetRepr::Sorted(items) => Some(items),
            SetRepr::Hash(_) => None,
        }
    }

    /// The sorted set of `items`.
    pub fn from_sorted(items: Items<Value>) -> PSet {
        PSet(SetRepr::Sorted(items))
    }

    /// The number of items.
    pub fn len(&self) -> usize {
        match &self.0 {
            SetRepr::Hash(trie) => trie.len(),
            SetRepr::Sorted(items) => items.len(),
        }
    }

    /// Whether the set has no items.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether `item` is a member.
    pub fn contains(&self, item: &Value) -> bool {
        match &self.0 {
            SetRepr::Hash(trie) => trie.get(item).is_some(),
            SetRepr::Sorted(items) => items.get(item).is_some(),
        }
    }

    /// The stored member equal to `item`, if present.
    pub fn get(&self, item: &Value) -> Option<&Value> {
        match &self.0 {
            SetRepr::Hash(trie) => trie.entry(item).map(|(k, _)| k),
            SetRepr::Sorted(items) => items.get(item),
        }
    }

    /// `conj`: the set with `item`; an existing member keeps its place.
    pub fn insert(&self, item: Value) -> PSet {
        if self.contains(&item) {
            return self.clone();
        }
        match &self.0 {
            SetRepr::Hash(trie) => PSet(SetRepr::Hash(trie.assoc(item, Value::Nil))),
            SetRepr::Sorted(items) => PSet(SetRepr::Sorted(items.insert(item))),
        }
    }

    /// `disj`: the set without `item`.
    pub fn remove(&self, item: &Value) -> PSet {
        match &self.0 {
            SetRepr::Hash(trie) => PSet(SetRepr::Hash(trie.dissoc(item))),
            SetRepr::Sorted(items) => PSet(SetRepr::Sorted(items.without(item))),
        }
    }

    /// The empty set of the same form, as `empty` returns it.
    pub fn empty_like(&self) -> PSet {
        match &self.0 {
            SetRepr::Hash(_) => PSet::new(),
            SetRepr::Sorted(items) => PSet(SetRepr::Sorted(items.empty_like())),
        }
    }

    /// The items in iteration order.
    pub fn iter(&self) -> impl Iterator<Item = &Value> + Clone {
        match &self.0 {
            SetRepr::Hash(trie) => SetIter::Hash(trie.iter()),
            SetRepr::Sorted(items) => SetIter::Sorted(items.items.iter()),
        }
    }

    /// The items as a new `Vec`, in iteration order.
    pub fn to_vec(&self) -> Vec<Value> {
        self.iter().cloned().collect()
    }

    /// The first item in iteration order.
    pub fn first(&self) -> Option<&Value> {
        self.iter().next()
    }

    /// The addresses of the shared storage, as [`crate::PVec::identity`].
    pub fn identity(&self) -> (usize, usize) {
        match &self.0 {
            SetRepr::Hash(trie) => trie.identity(),
            SetRepr::Sorted(items) => (Rc::as_ptr(&items.items) as usize, 1),
        }
    }

    /// Whether `self` and `other` are the same allocation.
    pub fn ptr_eq(&self, other: &PSet) -> bool {
        match (&self.0, &other.0) {
            (SetRepr::Hash(a), SetRepr::Hash(b)) => a.ptr_eq(b),
            (SetRepr::Sorted(a), SetRepr::Sorted(b)) => Rc::ptr_eq(&a.items, &b.items),
            _ => false,
        }
    }
}

/// The iterator of [`PSet::iter`].
#[derive(Clone)]
enum SetIter<'a> {
    /// Over a hashed set's trie.
    Hash(hamt::Iter<'a>),
    /// Over a sorted set's members.
    Sorted(std::slice::Iter<'a, Value>),
}

impl<'a> Iterator for SetIter<'a> {
    type Item = &'a Value;

    fn next(&mut self) -> Option<&'a Value> {
        match self {
            SetIter::Hash(trie) => trie.next().map(|(k, _)| k),
            SetIter::Sorted(items) => items.next(),
        }
    }
}

impl From<Vec<Value>> for PSet {
    /// The set of `items`; a repeated item keeps its first occurrence.
    fn from(items: Vec<Value>) -> PSet {
        items.into_iter().collect()
    }
}

impl FromIterator<Value> for PSet {
    fn from_iter<I: IntoIterator<Item = Value>>(items: I) -> PSet {
        items
            .into_iter()
            .fold(PSet::new(), |set, item| set.insert(item))
    }
}

impl fmt::Debug for PSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

#[cfg(test)]
#[path = "../tests/unit/pmap/mod.rs"]
mod tests;

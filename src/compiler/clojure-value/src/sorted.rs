//! The sorted form of the bootstrap interpreter's maps and sets (#1392).
//!
//! `sorted-map`, `sorted-set` and their `-by` forms build a [`crate::PMap`]
//! or [`crate::PSet`] of sorted form: its items in a vector, ascending under
//! the collection's [`Order`]. Every other path reads such a collection as
//! a map or a set, so it prints, hashes, compares and iterates as the JVM's
//! `PersistentTreeMap` and `PersistentTreeSet` do, in key order.
//!
//! A lookup binary-searches the vector. An update copies it, in linear time,
//! where the JVM's red-black tree copies O(log n) nodes; the interpreter only
//! runs at build time.
//!
//! INVARIANT: the operations of this crate order keys only by
//! [`Order::natural`]. A collection with a comparator function must be
//! searched and updated through [`Items::search_with`], which the interpreter
//! calls with the comparator; the plain operations look its keys up by `=`
//! and append a new key last.

use crate::Value;
use std::cmp::Ordering;
use std::rc::Rc;

/// `compare` in natural order, or `None` for values it cannot order.
pub type NaturalOrder = fn(&Value, &Value) -> Option<Ordering>;

/// The order of a sorted collection.
#[derive(Clone)]
pub struct Order {
    /// The comparator function, or `nil` for the natural order.
    pub comparator: Value,
    /// The natural order, as `compare` gives it.
    pub natural: NaturalOrder,
}

impl Order {
    /// Whether the collection orders by a comparator function.
    pub fn has_comparator(&self) -> bool {
        !matches!(self.comparator, Value::Nil)
    }
}

/// An item of a sorted collection: a set member or a map pair.
pub trait Keyed: Clone {
    /// The key the collection orders the item by.
    fn key(&self) -> &Value;
    /// The item for `found`, already stored, that `self` replaces: a map
    /// keeps the stored key with the new value, a set keeps the member.
    fn replacing(&self, found: &Self) -> Self;
}

impl Keyed for Value {
    fn key(&self) -> &Value {
        self
    }

    fn replacing(&self, found: &Self) -> Self {
        found.clone()
    }
}

impl Keyed for (Value, Value) {
    fn key(&self) -> &Value {
        &self.0
    }

    fn replacing(&self, found: &Self) -> Self {
        (found.0.clone(), self.1.clone())
    }
}

/// The items of a sorted collection, ascending under `order`.
#[derive(Clone)]
pub struct Items<T> {
    /// The items, shared between the copies that did not change them.
    pub(crate) items: Rc<Vec<T>>,
    /// The order of the items, shared by every copy.
    pub(crate) order: Rc<Order>,
}

impl<T: Keyed> Items<T> {
    /// No items, in `order`.
    pub(crate) fn empty(order: Order) -> Self {
        Items {
            items: Rc::new(Vec::new()),
            order: Rc::new(order),
        }
    }

    /// The empty collection of the same order, as `empty` returns it.
    pub(crate) fn empty_like(&self) -> Self {
        Items {
            items: Rc::new(Vec::new()),
            order: Rc::clone(&self.order),
        }
    }

    /// The position of `key`: `Ok` with its index, or `Err` with the index
    /// where it belongs. By the natural order, or by `=` for a collection
    /// with a comparator (see the module invariant).
    pub(crate) fn search(&self, key: &Value) -> Result<usize, usize> {
        if self.order.has_comparator() {
            let found = self.items.iter().position(|item| item.key() == key);
            return found.ok_or(self.items.len());
        }
        let natural = self.order.natural;
        self.items
            .binary_search_by(|item| natural(item.key(), key).unwrap_or(Ordering::Less))
    }

    /// The position of `key` under `compare`, a total order that may fail.
    ///
    /// # Errors
    ///
    /// Returns the first failure of `compare`.
    pub fn search_with<E>(
        &self,
        key: &Value,
        mut compare: impl FnMut(&Value, &Value) -> Result<Ordering, E>,
    ) -> Result<Result<usize, usize>, E> {
        let (mut low, mut high) = (0, self.items.len());
        while low < high {
            let middle = low + (high - low) / 2;
            match compare(self.items[middle].key(), key)? {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Ok(Ok(middle)),
            }
        }
        Ok(Err(low))
    }

    /// The stored item of `key`, if present.
    pub(crate) fn get(&self, key: &Value) -> Option<&T> {
        self.search(key).ok().map(|index| &self.items[index])
    }

    /// The items with `item` at `position`, a result of a search for its
    /// key: it replaces a found item, as [`Keyed::replacing`] says, or is
    /// inserted where it belongs.
    pub fn put(&self, position: Result<usize, usize>, item: T) -> Self {
        let mut items = (*self.items).clone();
        match position {
            Ok(index) => items[index] = item.replacing(&items[index]),
            Err(index) => items.insert(index, item),
        }
        self.with_items(items)
    }

    /// The items without the one at `index`; unchanged past the last item.
    pub fn remove(&self, index: usize) -> Self {
        if index >= self.items.len() {
            return self.clone();
        }
        let mut items = (*self.items).clone();
        items.remove(index);
        self.with_items(items)
    }

    /// `item` added by the plain operations: see the module invariant.
    pub(crate) fn insert(&self, item: T) -> Self {
        let position = self.search(item.key());
        self.put(position, item)
    }

    /// The items without `key`, searched by the plain operations.
    pub(crate) fn without(&self, key: &Value) -> Self {
        match self.search(key) {
            Ok(index) => self.remove(index),
            Err(_) => self.clone(),
        }
    }

    /// The items, ascending.
    pub fn as_slice(&self) -> &[T] {
        &self.items
    }

    /// The number of items.
    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    /// The order of the items.
    pub fn order(&self) -> &Order {
        &self.order
    }

    /// Items `items`, already in order, in this collection's order.
    fn with_items(&self, items: Vec<T>) -> Self {
        Items {
            items: Rc::new(items),
            order: Rc::clone(&self.order),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/sorted/mod.rs"]
mod tests;

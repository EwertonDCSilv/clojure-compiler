//! Lazy sequences and cons cells of the bootstrap interpreter (#1198).
//!
//! A [`LazySeq`] holds a zero-argument function until the interpreter
//! realizes it, then the seq the function returned, so the body runs at most
//! once, as `clojure.lang.LazySeq` memoizes it. A [`ConsCell`] pairs an item
//! with any tail, lazy or not, as `clojure.lang.Cons` does, so a `cons` onto
//! a lazy seq does not realize it. Realization calls interpreted code, which
//! this crate cannot do: `clojure-interp` realizes the values, and the
//! functions here only read what has been realized.

use crate::{List, Value};
use std::cell::RefCell;
use std::rc::Rc;

/// A lazy sequence: its unrealized body, or the seq the body produced.
pub struct LazySeq {
    /// The zero-argument function that produces the seq, until it ran.
    thunk: RefCell<Option<Value>>,
    /// The realized seq: `nil`, a non-empty list or a cons cell.
    value: RefCell<Option<Value>>,
    /// Whether the body is known to produce a non-empty seq, as for the
    /// tail of `iterate` or `repeat`, so `next` need not realize it.
    non_empty: bool,
}

impl LazySeq {
    /// A lazy seq whose body is the zero-argument function `thunk`.
    pub fn new(thunk: Value) -> Rc<LazySeq> {
        LazySeq::with_emptiness(thunk, false)
    }

    /// A lazy seq whose body `thunk` always produces a non-empty seq, as
    /// `clojure.lang.Iterate` and `clojure.lang.Repeat` are never empty.
    pub fn non_empty(thunk: Value) -> Rc<LazySeq> {
        LazySeq::with_emptiness(thunk, true)
    }

    /// A lazy seq of `thunk` that `non_empty` marks as never empty.
    fn with_emptiness(thunk: Value, non_empty: bool) -> Rc<LazySeq> {
        Rc::new(LazySeq {
            thunk: RefCell::new(Some(thunk)),
            value: RefCell::new(None),
            non_empty,
        })
    }

    /// Whether the seq is known to be non-empty before it is realized.
    pub fn is_non_empty(&self) -> bool {
        self.non_empty
    }

    /// The realized seq, or `None` while the body has not run.
    pub fn realized(&self) -> Option<Value> {
        self.value.borrow().clone()
    }

    /// Takes the body to run it; `None` once it ran or while it runs.
    pub fn take_thunk(&self) -> Option<Value> {
        self.thunk.borrow_mut().take()
    }

    /// Puts back a body whose run failed, so a later realization retries
    /// it, as the JVM keeps the function of a body that threw.
    pub fn restore_thunk(&self, thunk: Value) {
        *self.thunk.borrow_mut() = Some(thunk);
    }

    /// Records the seq the body produced.
    pub fn set_realized(&self, seq: Value) {
        *self.value.borrow_mut() = Some(seq);
    }
}

/// A seq of one item followed by any seqable tail.
pub struct ConsCell {
    /// The first item.
    pub first: Value,
    /// The rest: `nil`, a list, a lazy seq, another cell or a collection.
    pub rest: Value,
}

/// A cons cell of `first` and `rest`.
pub fn cons_cell(first: Value, rest: Value) -> Value {
    Value::Cons(Rc::new(ConsCell { first, rest }))
}

/// The items of the sequential value `v` as far as they are realized, or
/// `None` for a value that is not sequential or a lazy part not realized.
///
/// Lists, vectors, cons cells and realized lazy seqs are sequential.
pub fn realized_items(v: &Value) -> Option<Vec<Value>> {
    let mut items = Vec::new();
    let mut current = v.unmeta().clone();
    loop {
        current = match current {
            Value::Nil => return Some(items),
            Value::List(list) => return Some(extended(items, list.iter().cloned())),
            Value::Vector(vector) => return Some(extended(items, vector.iter().cloned())),
            Value::LazySeq(lazy) => lazy.realized()?,
            Value::Cons(cell) => {
                items.push(cell.first.clone());
                cell.rest.unmeta().clone()
            }
            _ => return None,
        };
    }
}

/// `items` followed by `more`.
fn extended(mut items: Vec<Value>, more: impl Iterator<Item = Value>) -> Vec<Value> {
    items.extend(more);
    items
}

/// Sequential equality of `a` and `b` when either is a lazy seq or a cons
/// cell: equal realized items, or the same unrealized lazy seq.
pub(crate) fn lazy_eq(a: &Value, b: &Value) -> bool {
    match (realized_items(a), realized_items(b)) {
        (Some(x), Some(y)) => x == y,
        _ => matches!((a, b), (Value::LazySeq(x), Value::LazySeq(y)) if Rc::ptr_eq(x, y)),
    }
}

/// Prints a lazy seq or a cons cell as a list of its realized items; a part
/// not realized prints as `...`, since printing here cannot run it.
pub(crate) fn write_lazy(out: &mut String, v: &Value, readable: bool) {
    match realized_items(v) {
        Some(items) => crate::write_value(out, &Value::List(List::from_vec(items)), readable),
        None => out.push_str("(...)"),
    }
}

#[cfg(test)]
#[path = "../tests/unit/lazy/mod.rs"]
mod tests;

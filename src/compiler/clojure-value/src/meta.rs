//! Metadata and reference cells of bootstrap values (ADR-0028 G14, #994).
//!
//! A symbol or collection with metadata is a [`Value::Meta`] wrapper around the
//! plain value. [`Value::unmeta`] returns the plain value: equality, printing
//! and the interpreter's primitives see it, so metadata never changes how a
//! value behaves. An `atom` is a [`Value::Atom`] cell, equal only to itself.

use crate::{RecordType, Value};
use std::rc::Rc;

/// A symbol or collection together with its metadata map, or a record.
pub struct Annotated {
    /// The plain value. INVARIANT: never itself a [`Value::Meta`].
    pub value: Value,
    /// The metadata map. INVARIANT: a map, nil only for a record without
    /// metadata.
    pub meta: Value,
    /// The record type of a record, whose value is then the map of its
    /// fields (#1267); `None` for any other value.
    pub record: Option<Rc<RecordType>>,
}

impl Value {
    /// The value without its metadata wrapper, or `self` when it has none.
    pub fn unmeta(&self) -> &Value {
        match self {
            Value::Meta(annotated) => &annotated.value,
            other => other,
        }
    }

    /// The metadata map of a symbol, collection, Var or atom, or nil when
    /// it has none.
    pub fn meta(&self) -> Value {
        match self {
            Value::Meta(annotated) => annotated.meta.clone(),
            Value::Var(var) => var.meta.borrow().clone(),
            Value::Atom(atom) => atom.meta.borrow().clone(),
            _ => Value::Nil,
        }
    }

    /// Whether the value can carry metadata: a symbol, list, vector, map or set.
    pub fn holds_meta(&self) -> bool {
        matches!(
            self.unmeta(),
            Value::Symbol(_) | Value::List(_) | Value::Vector(_) | Value::Map(_) | Value::Set(_)
        )
    }

    /// `self` with metadata `meta` in place of any previous metadata.
    ///
    /// Nil metadata yields the plain value. A value that cannot carry metadata
    /// returns unchanged, as syntax-quote type hints on other values need.
    ///
    /// # Errors
    ///
    /// Returns a user-facing message when `meta` is neither nil nor a map.
    ///
    /// # Examples
    ///
    /// ```
    /// use clojure_value::{PMap, PVec, Value};
    ///
    /// let meta = Value::Map(PMap::from_pairs(vec![(Value::Int(1), Value::Int(2))]));
    /// let vector = Value::Vector(PVec::from(vec![Value::Int(7)]));
    /// let tagged = vector.with_meta(meta.clone()).unwrap();
    /// assert_eq!(tagged, vector);
    /// assert_eq!(tagged.meta(), meta);
    /// ```
    pub fn with_meta(&self, meta: Value) -> Result<Value, String> {
        let plain = self.unmeta();
        match meta.unmeta() {
            Value::Nil | Value::Map(_) if self.record_type().is_some() => {
                let record = self.record_type().cloned();
                Ok(Value::record_with_meta(record, plain.clone(), meta))
            }
            Value::Nil => Ok(plain.clone()),
            Value::Map(_) if plain.holds_meta() => Ok(Value::Meta(Rc::new(Annotated {
                value: plain.clone(),
                meta,
                record: None,
            }))),
            Value::Map(_) => Ok(plain.clone()),
            other => Err(format!(
                "with-meta: esperava mapa ou nil, recebeu {}",
                other.type_name()
            )),
        }
    }
}

/// The plain values of `args`, or `None` when no argument carries metadata.
pub fn unmeta_all(args: &[Value]) -> Option<Vec<Value>> {
    args.iter()
        .any(|arg| matches!(arg, Value::Meta(_)))
        .then(|| args.iter().map(|arg| arg.unmeta().clone()).collect())
}

#[cfg(test)]
#[path = "../tests/unit/meta/mod.rs"]
mod tests;

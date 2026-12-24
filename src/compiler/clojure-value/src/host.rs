//! Host objects of the compiled core in the bootstrap interpreter (#1199).
//!
//! The compiled core builds some JVM types as host objects:
//! `(__cljn-host-object 'clojure.lang.Reduced [x])` is the value `reduced`
//! returns. A [`HostObject`] is that value in the interpreter: a class name
//! and the slots it was built with, so the compiled definitions of
//! `reduced`, `reduced?` and `unreduced` run there unchanged. A host object
//! equals only itself and prints as `#object[class]`.
//!
//! A slot can be replaced in place, as the compiled core's
//! `__cljn-host-object-set!` does to a `core.async` channel's state (#1247);
//! every holder of the object then sees the new value.

use crate::Value;
use std::cell::RefCell;

/// A value of a host class, as the compiled core's `__cljn-host-object`
/// builds it.
pub struct HostObject {
    /// The fully qualified class name, such as `clojure.lang.Reduced`.
    pub class: String,
    /// The values of the object's fields, read and replaced by index.
    slots: RefCell<Vec<Value>>,
}

impl HostObject {
    /// The object of class `class` with the field values `slots`.
    pub fn new(class: impl Into<String>, slots: Vec<Value>) -> Self {
        Self {
            class: class.into(),
            slots: RefCell::new(slots),
        }
    }

    /// The value of field `index`, or `None` past the last field.
    pub fn slot(&self, index: usize) -> Option<Value> {
        self.slots.borrow().get(index).cloned()
    }

    /// Replaces the value of field `index` with `value`; returns whether the
    /// field exists, leaving the object unchanged when it does not.
    pub fn set_slot(&self, index: usize, value: Value) -> bool {
        match self.slots.borrow_mut().get_mut(index) {
            Some(slot) => {
                *slot = value;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/host/mod.rs"]
mod tests;

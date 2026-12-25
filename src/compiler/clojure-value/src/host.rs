//! Host objects of the compiled core in the bootstrap interpreter (#1199).
//!
//! The compiled core builds some JVM types as host objects:
//! `(__cljn-host-object 'clojure.lang.Reduced [x])` is the value `reduced`
//! returns. A [`HostObject`] is that value in the interpreter: a class name
//! and the slots it was built with, so the compiled definitions of
//! `reduced`, `reduced?` and `unreduced` run there unchanged. A host object
//! equals only itself and prints as `#object[class]`, except a class with a
//! text slot, which prints as the native runtime does.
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

/// Classes whose slot 0 holds their text, which `str` gives and `pr` frames
/// as `#object[class "text"]`, as `write_object_form` in the native
/// runtime's `90_print.c` prints them.
const TEXT_CLASSES: [&str; 2] = ["java.net.URI", "java.time.Instant"];

/// Writes host `object` as `pr` (`readable`) or `str` prints it: the text
/// of a [`TEXT_CLASSES`] object, framed by `pr`; `#object[class]` otherwise.
pub(crate) fn write_host(out: &mut String, object: &HostObject, readable: bool) {
    let text = match object.slot(0) {
        Some(Value::Str(text)) if TEXT_CLASSES.contains(&object.class.as_str()) => text,
        _ => {
            out.push_str("#object[");
            out.push_str(&object.class);
            out.push(']');
            return;
        }
    };
    if !readable {
        out.push_str(&text);
        return;
    }
    out.push_str("#object[");
    out.push_str(&object.class);
    out.push_str(" \"");
    out.push_str(&text);
    out.push_str("\"]");
}

#[cfg(test)]
#[path = "../tests/unit/host/mod.rs"]
mod tests;

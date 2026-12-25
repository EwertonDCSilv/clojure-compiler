//! Host objects of the compiled core in the bootstrap interpreter (#1199).
//!
//! The compiled core builds some JVM types as host objects:
//! `(__cljn-host-object 'clojure.lang.Reduced [x])` is the value `reduced`
//! returns. A [`HostObject`] is that value in the interpreter: a class name
//! and the slots it was built with, so the compiled definitions of
//! `reduced`, `reduced?` and `unreduced` run there unchanged. A host object
//! equals only itself and prints as `#object[class]`, except the classes the
//! native runtime treats as values: UUIDs, Dates, tagged literals, reader
//! conditionals and files compare by their first two slots, and those, the
//! atomics and the classes with a text slot print as the runtime prints them
//! (#1280).
//!
//! A slot can be replaced in place, as the compiled core's
//! `__cljn-host-object-set!` does to a `core.async` channel's state (#1247);
//! every holder of the object then sees the new value.

use crate::Value;
use std::cell::RefCell;
use std::rc::Rc;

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

/// Classes printed as `#object[class "text"]`, the text being `str` of slot
/// 0 (the value of an atomic, a URI's text, a file's path), which `str`
/// alone gives, as `write_object_form` in the native runtime's `90_print.c`.
const OBJECT_FORM_CLASSES: [&str; 10] = [
    "java.lang.StringBuilder",
    "java.util.concurrent.atomic.AtomicLong",
    "java.util.concurrent.atomic.AtomicReference",
    "java.lang.Thread",
    "java.io.File",
    "sun.nio.fs.UnixPath",
    "java.net.URI",
    "java.time.Instant",
    "sun.nio.cs.UTF_8",
    "clojure.lang.Namespace",
];

/// Classes printed as `#object[class "class"]` and whose `str` is the class
/// name, as `write_class_object` in the native runtime's `90_print.c`
/// prints them without the JVM's identity hash (#1280).
const CLASS_FORM_CLASSES: [&str; 2] = ["java.lang.Object", "clojure.lang.PersistentQueue"];

/// Classes whose slots 0 and 1 make their value: two objects of one of them
/// are equal, and hash alike, when those slots are, as `host_value_class_p`
/// in the native runtime's `98_host_objects.c` decides (#1280).
const VALUE_CLASSES: [&str; 6] = [
    "java.util.UUID",
    "java.util.Date",
    "clojure.lang.TaggedLiteral",
    "clojure.lang.ReaderConditional",
    "java.io.File",
    "sun.nio.fs.UnixPath",
];

/// Whether `object` is of a [`VALUE_CLASSES`] class.
fn is_value_class(object: &HostObject) -> bool {
    VALUE_CLASSES.contains(&object.class.as_str())
}

/// Whether host objects `a` and `b` are equal: the same object, or two
/// objects of one value class with equal slots 0 and 1.
pub(crate) fn host_eq(a: &Rc<HostObject>, b: &Rc<HostObject>) -> bool {
    Rc::ptr_eq(a, b)
        || (is_value_class(a)
            && a.class == b.class
            && a.slot(0) == b.slot(0)
            && a.slot(1) == b.slot(1))
}

/// The hash of a value-class `object` from its slots 0 and 1, as the native
/// runtime combines them, or `None` for an object hashed by identity.
pub(crate) fn host_hash(object: &HostObject) -> Option<i32> {
    if !is_value_class(object) {
        return None;
    }
    let slot_hash = |index| object.slot(index).map_or(0, |value| crate::hasheq(&value));
    let seed = slot_hash(0) ^ 0x5bd1_e995_u32 as i32;
    Some(match object.slot(1) {
        None | Some(Value::Nil) => seed,
        Some(_) => seed.wrapping_mul(31).wrapping_add(slot_hash(1)),
    })
}

/// Writes host `object` as `pr` (`readable`) or `print` prints it, as the
/// native runtime's `write_host_object` does: a Date, Timestamp or UUID as
/// its literal, a tagged literal or reader conditional in its reader syntax,
/// an [`OBJECT_FORM_CLASSES`] object with its text, a [`CLASS_FORM_CLASSES`]
/// object with its class name, and any other as `#object[class]`.
/// `readable` only selects how the strings inside a
/// reader value print; [`host_str`] gives the `str` text.
pub(crate) fn write_host(out: &mut String, object: &HostObject, readable: bool) {
    let class = object.class.as_str();
    if write_instant(out, object) || write_reader_value(out, object, readable) {
        return;
    }
    let text = if OBJECT_FORM_CLASSES.contains(&class) {
        Some(slot_text(object))
    } else {
        CLASS_FORM_CLASSES
            .contains(&class)
            .then(|| class.to_string())
    };
    if let Some(text) = text {
        out.push_str("#object[");
        out.push_str(class);
        out.push_str(" \"");
        out.push_str(&text);
        out.push_str("\"]");
        return;
    }
    match object.slot(0) {
        Some(Value::Str(text)) if class == "java.util.UUID" => {
            out.push_str("#uuid \"");
            out.push_str(&text);
            out.push('"');
        }
        _ => {
            out.push_str("#object[");
            out.push_str(class);
            out.push(']');
        }
    }
}

/// The `str` text of host `object`, its `toString` on the JVM: a Date's
/// `Date.toString`, a UUID's text, an [`OBJECT_FORM_CLASSES`] object's text,
/// the class name of a reader value or a [`CLASS_FORM_CLASSES`] object, and
/// the `print` form of any other.
pub(crate) fn host_str(object: &HostObject) -> String {
    let class = object.class.as_str();
    match (class, object.slot(0)) {
        ("java.util.Date", Some(Value::Int(millis))) => crate::instant_text::date_string(millis),
        ("java.util.UUID", Some(Value::Str(text))) => text.to_string(),
        ("clojure.lang.ReaderConditional" | "clojure.lang.TaggedLiteral", _) => class.to_string(),
        _ if CLASS_FORM_CLASSES.contains(&class) => class.to_string(),
        _ if OBJECT_FORM_CLASSES.contains(&class) => slot_text(object),
        _ => {
            let mut out = String::new();
            write_host(&mut out, object, false);
            out
        }
    }
}

/// The `str` text of slot 0 of `object`.
fn slot_text(object: &HostObject) -> String {
    let mut text = String::new();
    crate::write_value(&mut text, &object.slot(0).unwrap_or(Value::Nil), false);
    text
}

/// Writes a Date or a Timestamp as the `#inst` literal that
/// [`crate::instant_text`] renders; returns whether `object` was one.
fn write_instant(out: &mut String, object: &HostObject) -> bool {
    let text = match (object.class.as_str(), object.slot(0), object.slot(1)) {
        ("java.util.Date", Some(Value::Int(millis)), _) => {
            crate::instant_text::inst_literal(millis)
        }
        ("java.sql.Timestamp", Some(Value::Int(millis)), Some(Value::Int(nanos))) => {
            crate::instant_text::timestamp_literal(millis, nanos)
        }
        _ => return false,
    };
    out.push_str(&text);
    true
}

/// Writes a reader conditional as `#?form` or `#?@form`, or a tagged literal
/// as `#tag form`; returns whether `object` was one.
fn write_reader_value(out: &mut String, object: &HostObject, readable: bool) -> bool {
    let class = object.class.as_str();
    let (form, prefix) = match class {
        "clojure.lang.ReaderConditional" => {
            let splicing = matches!(object.slot(1), Some(Value::Bool(true)));
            (object.slot(0), if splicing { "#?@" } else { "#?" })
        }
        "clojure.lang.TaggedLiteral" => (object.slot(1), "#"),
        _ => return false,
    };
    out.push_str(prefix);
    if class == "clojure.lang.TaggedLiteral" {
        crate::write_value(out, &object.slot(0).unwrap_or(Value::Nil), readable);
        out.push(' ');
    }
    crate::write_value(out, &form.unwrap_or(Value::Nil), readable);
    true
}

#[cfg(test)]
#[path = "../tests/unit/host/mod.rs"]
mod tests;

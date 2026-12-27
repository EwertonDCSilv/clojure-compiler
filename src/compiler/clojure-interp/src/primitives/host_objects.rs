//! The host-object primitives of the compiled core in the bootstrap
//! interpreter (#1197, #1199).
//!
//! The tranche of the compiled core ([`crate::core_tranche`]) calls
//! `__cljn-host-object`, `__cljn-host-object?`, `__cljn-host-object-class`,
//! `__cljn-host-object-slot`, `__cljn-host-object-set!` and
//! `__cljn-persistent-vector?`. Here they build, read and update
//! [`HostObject`] values, so `reduced` and the folds that test for
//! it run the compiled definitions. `__cljn-host-object-class` also names a
//! lazy seq `clojure.lang.LazySeq` and a cons cell `clojure.lang.Iterate`,
//! the classes the compiled core takes a lazy prefix of (#1198): a cons cell
//! starts `iterate` here and may hold an infinite tail.
//!
//! A regex is the compiled core's Pattern (#1281): its slot 0 is its source
//! and slot 1 its engine program, the regex itself, for
//! [`super::runtime_regex`].
//!
//! A native character reader ([`super::char_readers`]) is a host object
//! here but not to the compiled core, as the runtime's readers are not host
//! objects (#1358): `__cljn-host-object?` is false of it and
//! `__cljn-host-object-class` nil.
//!
//! An interpreter exception is the compiled core's Throwable host object
//! (#1292): its class is the exception's, and its slots 0, 1 and 2 are its
//! message, cause and data, as `host-throwable` lays them out. A native
//! Object[], long[], char[], short[] or byte[] of the compiled core
//! ([`array_items`]) is a sequence of the items of its slot 0, so `count`,
//! `seq`, `nth` and `alength` read it.

use super::install_fn;
use crate::Interp;
use clojure_syntax::Name;
use clojure_value::{HostObject, PVec, Thrown, Value};
use std::rc::Rc;

/// Installs the host-object primitives into `it`.
pub(crate) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-host-object", |a| match a {
        [Value::Symbol(class), Value::Vector(slots)] => Ok(host_object(class, &slots.to_vec())),
        _ => Err("__cljn-host-object requer o símbolo da classe e o vetor de campos".into()),
    });
    install_fn(it, "__cljn-host-object?", |a| match a {
        [value] => Ok(Value::Bool(
            matches!(value, Value::Host(_)) && !super::char_readers::is_native_reader(value),
        )),
        _ => Err("__cljn-host-object? requer 1 argumento".into()),
    });
    install_fn(it, "__cljn-host-object-class", |a| match a {
        [value] => {
            Ok(class_of(value).map_or(Value::Nil, |class| Value::symbol(Name::simple(class))))
        }
        _ => Err("__cljn-host-object-class requer 1 argumento".into()),
    });
    install_fn(it, "__cljn-host-object-slot", |a| match a {
        [Value::Host(object), Value::Int(index)] => slot(object, *index),
        [Value::Namespace(ns), Value::Int(0)] => Ok(Value::symbol(Name::simple(&*ns.name))),
        [Value::Exception(thrown), Value::Int(index)] => exception_slot(thrown, *index),
        [regex @ Value::Regex(source), Value::Int(index)] => pattern_slot(regex, source, *index),
        _ => Err("__cljn-host-object-slot requer um objeto de host e um índice".into()),
    });
    install_fn(it, "__cljn-host-object-set!", |a| match a {
        [Value::Host(object), Value::Int(index), value] => set_slot(object, *index, value),
        _ => Err("__cljn-host-object-set! requer um objeto de host, um índice e um valor".into()),
    });
    install_fn(it, "__cljn-persistent-vector?", |a| match a {
        [value] => Ok(Value::Bool(matches!(value, Value::Vector(_)))),
        _ => Err("__cljn-persistent-vector? requer 1 argumento".into()),
    });
}

/// The host object of class `class` with `slots`.
fn host_object(class: &Name, slots: &[Value]) -> Value {
    Value::Host(Rc::new(HostObject::new(class.to_string(), slots.to_vec())))
}

/// The class the compiled core sees for `value`, `None` for a value that
/// is not a host object or a lazy seq, or is a native reader.
fn class_of(value: &Value) -> Option<&str> {
    match value {
        _ if super::char_readers::is_native_reader(value) => None,
        Value::Host(object) => Some(&object.class),
        Value::Namespace(_) => Some("clojure.lang.Namespace"),
        Value::Exception(thrown) => Some(&thrown.class),
        Value::LazySeq(_) => Some("clojure.lang.LazySeq"),
        Value::Cons(_) => Some("clojure.lang.Iterate"),
        Value::Regex(_) => Some("java.util.regex.Pattern"),
        _ => None,
    }
}

/// The slot `index` of regex `regex`, of source `source`, as a Pattern of
/// the compiled core: 0 is its source and 1 its engine program, the regex
/// itself (#1281).
fn pattern_slot(regex: &Value, source: &str, index: i64) -> Result<Value, String> {
    match index {
        0 => Ok(Value::str(source)),
        1 => Ok(regex.clone()),
        _ => Err(format!("java.util.regex.Pattern não tem o campo {index}")),
    }
}

/// The slot `index` of `object`.
fn slot(object: &HostObject, index: i64) -> Result<Value, String> {
    usize::try_from(index)
        .ok()
        .and_then(|i| object.slot(i))
        .ok_or_else(|| format!("{} não tem o campo {index}", object.class))
}

/// The slot `index` of the Throwable host object that `thrown` stands for:
/// its message, cause or data.
fn exception_slot(thrown: &Thrown, index: i64) -> Result<Value, String> {
    match index {
        0 => Ok(thrown.message.as_deref().map_or(Value::Nil, Value::str)),
        1 => Ok(thrown.cause.clone()),
        2 => Ok(thrown.data.clone()),
        _ => Err(format!("{} não tem o campo {index}", thrown.class)),
    }
}

/// The classes of the compiled core's native arrays: Object[], long[],
/// char[] and short[] (#1313), the byte arrays of [`super::byte_arrays`]
/// (#1312), and ArrayList (#1345), which keeps its items the same way.
const ARRAY_CLASSES: [&str; 6] = [
    "[Ljava.lang.Object;",
    "[J",
    "[C",
    "[S",
    "java.util.ArrayList",
    super::byte_arrays::BYTE_ARRAY_CLASS,
];

/// The field `key` of reader value `value`, as keyword lookup reads it
/// (#1280): `:tag` and `:form` of a tagged literal, `:form` and `:splicing?`
/// of a reader conditional; `None` for another key or value, as
/// `host_reader_get` in the native runtime's `98_host_objects.c` decides.
pub(crate) fn reader_field(value: &Value, key: &Value) -> Option<Value> {
    let (Value::Host(object), Value::Keyword(name)) = (value, key) else {
        return None;
    };
    if name.ns.is_some() {
        return None;
    }
    let index = match (object.class.as_str(), name.name.as_str()) {
        ("clojure.lang.TaggedLiteral", "tag") | ("clojure.lang.ReaderConditional", "form") => 0,
        ("clojure.lang.TaggedLiteral", "form")
        | ("clojure.lang.ReaderConditional", "splicing?") => 1,
        _ => return None,
    };
    object.slot(index)
}

/// The items of `value`, in index order, when it is a native array of the
/// compiled core, whose slot 0 holds them as a vector or as a transient
/// vector (#1360); a byte array's signed Longs are boxed as Bytes (#1364).
pub(crate) fn array_items(value: &Value) -> Option<PVec> {
    match value.unmeta() {
        Value::Host(object) if ARRAY_CLASSES.contains(&&*object.class) => {
            let slot = object.slot(0)?;
            let Value::Vector(items) = super::transients::held(&slot).unwrap_or(slot) else {
                return None;
            };
            match object.class == super::byte_arrays::BYTE_ARRAY_CLASS {
                true => Some(items.iter().map(boxed_item).collect()),
                false => Some(items),
            }
        }
        _ => None,
    }
}

/// The immutable snapshot stored by a native LinkedList.
pub(crate) fn linked_list_items(value: &Value) -> Option<PVec> {
    let Value::Host(object) = value.unmeta() else {
        return None;
    };
    if object.class != "java.util.LinkedList" {
        return None;
    }
    match object.slot(0)? {
        Value::Vector(items) => Some(items),
        _ => None,
    }
}

/// The Byte of a byte array's signed item `item`.
fn boxed_item(item: &Value) -> Value {
    match item {
        Value::Int(n) => super::numbers::boxed_byte(*n as i8),
        other => other.clone(),
    }
}

/// Replaces the slot `index` of `object` with `value` and returns `value`,
/// as the runtime's `cljn_host_object_set` does.
fn set_slot(object: &HostObject, index: i64, value: &Value) -> Result<Value, String> {
    usize::try_from(index)
        .ok()
        .filter(|&i| object.set_slot(i, value.clone()))
        .map(|_| value.clone())
        .ok_or_else(|| "objeto do host: índice de campo inválido".to_string())
}

#[cfg(test)]
#[path = "../../tests/unit/host_objects/mod.rs"]
mod tests;

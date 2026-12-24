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

use super::install_fn;
use crate::Interp;
use clojure_syntax::Name;
use clojure_value::{HostObject, Value};
use std::rc::Rc;

/// Installs the host-object primitives into `it`.
pub(crate) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-host-object", |a| match a {
        [Value::Symbol(class), Value::Vector(slots)] => Ok(host_object(class, &slots.to_vec())),
        _ => Err("__cljn-host-object requer o símbolo da classe e o vetor de campos".into()),
    });
    install_fn(it, "__cljn-host-object?", |a| match a {
        [value] => Ok(Value::Bool(matches!(value, Value::Host(_)))),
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
/// is not a host object or a lazy seq.
fn class_of(value: &Value) -> Option<&str> {
    match value {
        Value::Host(object) => Some(&object.class),
        Value::LazySeq(_) => Some("clojure.lang.LazySeq"),
        Value::Cons(_) => Some("clojure.lang.Iterate"),
        _ => None,
    }
}

/// The slot `index` of `object`.
fn slot(object: &HostObject, index: i64) -> Result<Value, String> {
    usize::try_from(index)
        .ok()
        .and_then(|i| object.slot(i))
        .ok_or_else(|| format!("{} não tem o campo {index}", object.class))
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

//! `clojure.lang.PersistentQueue` values in the bootstrap interpreter (#1247).
//!
//! The compiled core builds a queue as a host object whose slot 0 holds its
//! items as a vector, front first (`core_compiled.clj`, #363), and the
//! interpreter loads `PersistentQueue/EMPTY` from there. The collection
//! natives use these helpers to treat that object as the runtime does: `conj`
//! adds at the back, `peek` and `first` read the front, `pop` drops it and
//! leaves an empty queue unchanged, and `seq`, `count` and `empty?` read the
//! items. `core.async` keeps its channels' buffers and its dispatch queue in
//! such queues.
//!
//! `pop` and `rest` copy the remaining items in linear time, where the JVM
//! shares them in constant time.

use super::install_fn;
use crate::Interp;
use clojure_value::{HostObject, PVec, Value};
use std::rc::Rc;

/// The class of the compiled core's queue host object.
const QUEUE_CLASS: &str = "clojure.lang.PersistentQueue";

/// Installs `__cljn-queue-pop`, the queue case of the core's `pop`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-queue-pop", |a| match a {
        [value] => queue_items(value)
            .map(|items| pop(value, &items))
            .ok_or_else(|| "__cljn-queue-pop requer uma PersistentQueue".to_string()),
        _ => Err("__cljn-queue-pop requer 1 argumento".into()),
    });
}

/// The items of `value`, front first, when it is a queue.
pub(crate) fn queue_items(value: &Value) -> Option<PVec> {
    match value.unmeta() {
        Value::Host(object) if object.class == QUEUE_CLASS => match object.slot(0) {
            Some(Value::Vector(items)) => Some(items),
            _ => None,
        },
        _ => None,
    }
}

/// The queue of `items`, front first.
pub(crate) fn queue_of(items: PVec) -> Value {
    Value::Host(Rc::new(HostObject::new(
        QUEUE_CLASS,
        vec![Value::Vector(items)],
    )))
}

/// `queue`, whose items are `items`, without its front item; an empty queue
/// is returned as is, as on the JVM.
fn pop(queue: &Value, items: &PVec) -> Value {
    if items.is_empty() {
        return queue.clone();
    }
    queue_of(items.iter().skip(1).cloned().collect())
}

#[cfg(test)]
#[path = "../../tests/unit/queues/mod.rs"]
mod tests;

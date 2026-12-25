//! Reads of the bootstrap interpreter's transients (#1360).
//!
//! `transient` in `core.clj` builds a host object of the JVM's transient
//! class whose slot 0 holds the persistent collection and slot 1 whether it
//! is still editable. The bang operations live in `core.clj`; the natives
//! `count`, `nth`, `get` and `contains?` and a transient called as a function
//! read through [`held`], as the JVM's transients are `Counted`, `Indexed`,
//! `ILookup` and `IFn`. A transient is no seq, so the seq natives do not.

use clojure_value::Value;

/// The JVM classes of the transients `transient` builds.
const TRANSIENT_CLASSES: [&str; 4] = [
    "clojure.lang.PersistentVector$TransientVector",
    "clojure.lang.PersistentArrayMap$TransientArrayMap",
    "clojure.lang.PersistentHashMap$TransientHashMap",
    "clojure.lang.PersistentHashSet$TransientHashSet",
];

/// The collection transient `value` holds, or `None` when `value` is no
/// transient. A transient after `persistent!` still reads its last value,
/// where the JVM throws; the bang operations reject it.
pub(crate) fn held(value: &Value) -> Option<Value> {
    match value.unmeta() {
        Value::Host(object) if TRANSIENT_CLASSES.contains(&object.class.as_str()) => object.slot(0),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/transients/mod.rs"]
mod tests;

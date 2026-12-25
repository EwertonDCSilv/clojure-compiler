//! The `clojure.lang` interfaces and `Object` methods that a `reify`
//! implements through the runtime's core capabilities (#1366).
//!
//! The runtime's `count`, `get`, `nth`, `seq`, calls, `deref`, `meta`,
//! `with-meta`, `hash`, `=` and `str` dispatch a host object they do not handle
//! themselves to a core capability: a method registered for the object's
//! class under a reserved negative method ID (ADR-0008). [`capability`] gives
//! the capability that implements an interface method of some arity, and
//! [`capability_id`] its ID, which `extend-type` registers.
//!
//! ABI: the IDs match the `CORE_*` method IDs of
//! `runtime/60_records_and_dispatch.c`.

use crate::records::TO_STRING_METHOD;

/// The capability of a reified object's metadata, which every `reify` has.
pub(crate) const META: &str = "-meta";

/// The capability of a copy of a reified object with other metadata.
pub(crate) const WITH_META: &str = "-with-meta";

/// The most arguments an `invoke` method takes after the receiver, as the
/// JVM's `IFn` declares.
const MAX_INVOKE_ARGS: usize = 20;

/// `(interface, method, parameters with the receiver, capability)`; `None`
/// parameters accept every `invoke` arity.
const METHODS: [(&str, &str, Option<usize>, &str); 13] = [
    ("Counted", "count", Some(1), "-count"),
    ("ILookup", "valAt", Some(2), "-lookup"),
    ("ILookup", "valAt", Some(3), "-lookup-not-found"),
    ("Indexed", "nth", Some(2), "-nth"),
    ("Indexed", "nth", Some(3), "-nth-not-found"),
    ("Seqable", "seq", Some(1), "-seq"),
    ("IFn", "invoke", None, "-invoke"),
    ("IFn", "applyTo", Some(2), "-apply-to"),
    ("IDeref", "deref", Some(1), "-deref"),
    ("IHashEq", "hasheq", Some(1), "-hasheq"),
    ("Object", "toString", Some(1), TO_STRING_METHOD),
    ("Object", "equals", Some(2), "-equals"),
    ("Object", "hashCode", Some(1), "-hash-code"),
];

/// Each capability name and its reserved method ID.
///
/// ABI: `CORE_*` in `runtime/60_records_and_dispatch.c`.
const IDS: [(&str, i64); 16] = [
    ("-assoc", -1),
    ("-nth", -2),
    ("-nth-not-found", -3),
    (TO_STRING_METHOD, -4),
    ("-count", -5),
    ("-lookup", -6),
    ("-lookup-not-found", -7),
    ("-seq", -8),
    ("-invoke", -9),
    ("-apply-to", -10),
    ("-deref", -11),
    ("-hasheq", -12),
    ("-equals", -13),
    ("-hash-code", -14),
    (META, -15),
    (WITH_META, -16),
];

/// `clojure.lang.Fn`, the marker interface of compiled functions, which a
/// `reify` of `IFn` may also list; it has no methods.
const MARKERS: [&str; 1] = ["Fn"];

/// The short name of the interface `name` names, `clojure.lang.Counted` or
/// `Counted`, `java.lang.Object` or `Object`, when a `reify` may implement it.
pub(crate) fn interface(name: &str) -> Option<&'static str> {
    let short = name
        .strip_prefix("clojure.lang.")
        .or_else(|| name.strip_prefix("java.lang."))
        .unwrap_or(name);
    METHODS
        .iter()
        .map(|&(interface, ..)| interface)
        .chain(MARKERS)
        .find(|&interface| interface == short)
}

/// The capability that implements `method` of `interface`, as [`interface`]
/// names it, with `params` parameters including the receiver.
pub(crate) fn capability(interface: &str, method: &str, params: usize) -> Option<&'static str> {
    let invoke_arity = (1..=MAX_INVOKE_ARGS + 1).contains(&params);
    METHODS
        .iter()
        .find(|&&(i, m, arity, _)| {
            i == interface && m == method && arity.map_or(invoke_arity, |n| n == params)
        })
        .map(|&(.., capability)| capability)
}

/// The reserved method ID of the capability `name`, or `None` for a program
/// method.
pub(crate) fn capability_id(name: &str) -> Option<i64> {
    IDS.iter().find(|&&(n, _)| n == name).map(|&(_, id)| id)
}

#[cfg(test)]
#[path = "../tests/unit/core_interfaces/mod.rs"]
mod tests;

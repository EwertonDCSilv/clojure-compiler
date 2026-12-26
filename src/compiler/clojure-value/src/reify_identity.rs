//! Hash and equality identities of reified values in the interpreter (#1367).
//!
//! The interpreter builds a `reify` as a map from `:clojure.core/reify` to its
//! method sections. This crate hashes and compares collection items without
//! calling interpreted code, so when a reified value defines `hasheq` or
//! `hashCode`, the interpreter computes the hash once, when it builds the
//! value, finds an earlier value its `equals` method accepts, and stores
//! their shared identity under [`REIFY_IDENTITY_KEY`]: a host object of class
//! [`REIFY_IDENTITY_CLASS`] whose slot 0 holds the hash. Every value of one
//! equivalence class holds the same identity object.
//!
//! [`hasheq`](crate::hasheq) of such a map is the stored hash, and two such
//! maps are equal exactly when they hold the same identity object, so sets,
//! map keys, `distinct` and `frequencies` see the methods' results.
//!
//! INVARIANT: a map holds an identity only as the second of exactly two
//! entries the interpreter's `__reify` builds; any other map hashes and
//! compares structurally.

use crate::{HostObject, PMap, Value};
use std::rc::Rc;

/// The key of a reified value's identity: `:clojure.core/reify-identity`.
pub const REIFY_IDENTITY_KEY: (&str, &str) = ("clojure.core", "reify-identity");

/// The class of the host object that is a reified value's identity.
pub const REIFY_IDENTITY_CLASS: &str = "clojure.core.ReifyIdentity";

/// The identity object of the reified value `map`, or `None` for a map
/// without one. Reads at most two entries.
pub(crate) fn identity_of(map: &PMap) -> Option<Rc<HostObject>> {
    if map.len() != 2 {
        return None;
    }
    map.iter().find_map(|(key, value)| match (key, value) {
        (Value::Keyword(name), Value::Host(object))
            if object.class == REIFY_IDENTITY_CLASS && is_identity_key(name) =>
        {
            Some(object.clone())
        }
        _ => None,
    })
}

/// The hash stored in identity object `identity`; 0 if slot 0 is not an
/// integer, which the interpreter never builds.
pub(crate) fn identity_hash(identity: &HostObject) -> i32 {
    match identity.slot(0) {
        // The interpreter stores the method's result as a 32-bit int.
        Some(Value::Int(hash)) => hash as i32,
        _ => 0,
    }
}

/// Whether the reified maps `a` and `b` are equal by identity: `Some` with
/// the answer when either holds an identity, `None` when neither does.
pub(crate) fn identity_eq(a: &PMap, b: &PMap) -> Option<bool> {
    match (identity_of(a), identity_of(b)) {
        (None, None) => None,
        (Some(x), Some(y)) => Some(Rc::ptr_eq(&x, &y)),
        _ => Some(false),
    }
}

/// Whether keyword `name` is [`REIFY_IDENTITY_KEY`].
fn is_identity_key(name: &crate::SymName) -> bool {
    name.ns.as_deref() == Some(REIFY_IDENTITY_KEY.0) && name.name == REIFY_IDENTITY_KEY.1
}

#[cfg(test)]
#[path = "../tests/unit/reify_identity/mod.rs"]
mod tests;

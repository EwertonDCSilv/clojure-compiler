//! Hash identities of reified values (#1367).
//!
//! The natives of `clojure-value` hash and compare the items of sets, map
//! keys, `distinct` and `frequencies` without calling interpreted code, so a
//! reified value's `hasheq`, `hashCode` and `equals` methods run when the
//! value is built instead. `__reify` in `core.clj` passes each reified map to
//! `__reify-identity`, which [`Interp::reified_native`](crate::Interp) routes
//! to [`Interp::reify_identity`]: when the value has a hash method, the
//! interpreter calls it, looks among the live values built earlier with the
//! same hash for one its `equals` method accepts, and gives the new value
//! that value's identity, or a new one (see `clojure_value::REIFY_IDENTITY_KEY`).
//!
//! Differences from the JVM, which calls the methods at each lookup: the
//! methods run once, when the value is built, and their results stay fixed,
//! as the JVM's hash collections already assume of their keys; `equals` runs
//! with the new value as receiver, as `HashMap` calls `key.equals(existing)`.
//!
//! The registry holds only weak references to the identity objects, so it
//! keeps no reified value alive; a dead entry is dropped when its bucket is
//! next searched, and every entry is swept once the registry doubles.

use crate::{reified, Interp, E};
use clojure_span::Span;
use clojure_syntax::Name;
use clojure_value::{HostObject, Value, REIFY_IDENTITY_CLASS, REIFY_IDENTITY_KEY};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// Entries the registry holds before its first full sweep.
const FIRST_SWEEP: usize = 1024;

/// The identity objects of the reified values built so far, by hash.
pub(crate) struct Registry {
    /// Weak references to identity objects, by their stored hash.
    buckets: HashMap<i32, Vec<Weak<HostObject>>>,
    /// Entries across every bucket, dead ones included.
    entries: usize,
    /// Entry count at which [`Registry::sweep`] runs next.
    sweep_at: usize,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            buckets: HashMap::new(),
            entries: 0,
            sweep_at: FIRST_SWEEP,
        }
    }
}

impl Registry {
    /// The live identity objects of bucket `hash`, dropping its dead entries.
    fn live(&mut self, hash: i32) -> Vec<Rc<HostObject>> {
        let Some(bucket) = self.buckets.get_mut(&hash) else {
            return Vec::new();
        };
        let before = bucket.len();
        let live: Vec<Rc<HostObject>> = bucket.iter().filter_map(Weak::upgrade).collect();
        bucket.retain(|weak| weak.strong_count() > 0);
        self.entries -= before - bucket.len();
        live
    }

    /// Records `identity` under `hash`, sweeping the registry when it has
    /// doubled since the last sweep. Amortized O(1).
    fn insert(&mut self, hash: i32, identity: &Rc<HostObject>) {
        self.buckets
            .entry(hash)
            .or_default()
            .push(Rc::downgrade(identity));
        self.entries += 1;
        if self.entries >= self.sweep_at {
            self.sweep();
        }
    }

    /// Drops every dead entry and empty bucket. O(entries).
    fn sweep(&mut self) {
        self.buckets.retain(|_, bucket| {
            bucket.retain(|weak| weak.strong_count() > 0);
            !bucket.is_empty()
        });
        self.entries = self.buckets.values().map(Vec::len).sum();
        self.sweep_at = FIRST_SWEEP.max(2 * self.entries);
    }

    /// Entries across every bucket, dead ones included (tests only).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries
    }
}

impl Interp {
    /// `value` with its hash identity when it is a reified map with a
    /// `hasheq` or `hashCode` method, else `value` unchanged; see the module
    /// documentation.
    ///
    /// # Errors
    ///
    /// The failure of a method, or a hash method that returns no integer.
    pub(crate) fn reify_identity(&mut self, value: Value, span: Option<Span>) -> E {
        let Some(methods) = reified::hash_methods(&value) else {
            return Ok(value);
        };
        let hash = match self.invoke(&methods.hash, vec![value.clone()], span)? {
            // The JVM methods return an int; the interpreter keeps 32 bits.
            Value::Int(hash) => hash as i32,
            other => {
                let msg = format!(
                    "hasheq de reify deve devolver inteiro, não {}",
                    other.type_name()
                );
                return Err(crate::EvalError { msg, span }.into());
            }
        };
        let found = match &methods.equals {
            Some(equals) => self.equal_identity(hash, &value, equals, span)?,
            None => None,
        };
        let identity = found.unwrap_or_else(|| self.new_identity(hash, &value));
        Ok(with_identity(&value, identity))
    }

    /// The identity of a live value with hash `hash` that `(equals value
    /// other)` accepts, or `None`.
    fn equal_identity(
        &mut self,
        hash: i32,
        value: &Value,
        equals: &Value,
        span: Option<Span>,
    ) -> Result<Option<Rc<HostObject>>, crate::Control> {
        for identity in self.reify_identities.live(hash) {
            let other = identity.slot(1).unwrap_or(Value::Nil);
            let accepted = self.invoke(equals, vec![value.clone(), other], span)?;
            if accepted.is_truthy() {
                return Ok(Some(identity));
            }
        }
        Ok(None)
    }

    /// A new identity with hash `hash` whose representative is `value`, the
    /// reified map without an identity, so the identity keeps no cycle.
    fn new_identity(&mut self, hash: i32, value: &Value) -> Rc<HostObject> {
        let slots = vec![Value::Int(i64::from(hash)), value.clone()];
        let identity = Rc::new(HostObject::new(REIFY_IDENTITY_CLASS, slots));
        self.reify_identities.insert(hash, &identity);
        identity
    }

    /// Entries of the identity registry, dead ones included (tests only).
    #[cfg(test)]
    pub(crate) fn reify_identity_entries(&self) -> usize {
        self.reify_identities.len()
    }
}

/// Reified map `value` with `identity` under the identity key; `value`
/// itself if it is no map, which `__reify` never passes.
fn with_identity(value: &Value, identity: Rc<HostObject>) -> Value {
    let key = Value::keyword(Name::qualified(REIFY_IDENTITY_KEY.0, REIFY_IDENTITY_KEY.1));
    match value {
        Value::Map(map) => Value::Map(map.assoc(key, Value::Host(identity))),
        other => other.clone(),
    }
}

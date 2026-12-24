//! `clojure.core/hash` of the bootstrap interpreter (#1201): the JVM
//! `clojure.lang.Util/hasheq` of [`clojure_value::hasheq`], so a macro that
//! hashes at build time sees the value the compiled program sees and
//! `(= a b)` implies equal hashes.
//!
//! The interpreter realizes every lazy seq the argument holds before the
//! native runs (`REALIZES_NESTED` in `crate::lazy`).

use super::{install_fn, one, Interp};
use clojure_value::{hasheq, Value};

/// Installs `hash`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "hash", |a| Ok(Value::Int(i64::from(hasheq(one(a)?)))));
}

#[cfg(test)]
#[path = "../../tests/unit/hashing/mod.rs"]
mod tests;

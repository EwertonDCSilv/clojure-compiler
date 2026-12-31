//! `clojure.core/hash` of the bootstrap interpreter (#1201): the JVM
//! `clojure.lang.Util/hasheq` of [`clojure_value::hasheq`], so a macro that
//! hashes at build time sees the value the compiled program sees and
//! `(= a b)` implies equal hashes.
//!
//! The interpreter realizes every lazy seq the argument holds before the
//! native runs (`REALIZES_NESTED` in `crate::lazy`).
//!
//! `__cljn-hasheq` is the runtime's `cljn_hasheq` (`runtime/86_hasheq.c`)
//! that the compiled core's `hash-ordered-coll`, `hash-unordered-coll`,
//! `mix-collection-hash` and `System/identityHashCode` call (#1281).

use super::{install_fn, one, Interp};
use clojure_value::{hasheq, identity_hash, mix_coll_hash, Value};

/// `__cljn-hasheq` operation: `(hash x)` of a scalar.
const SCALAR: i64 = 0;
/// `__cljn-hasheq` operation: `31 * x + y` as 32-bit ints.
const ORDERED_STEP: i64 = 1;
/// `__cljn-hasheq` operation: `x + y` as 32-bit ints.
const UNORDERED_STEP: i64 = 2;
/// `__cljn-hasheq` operation: `Murmur3.mixCollHash(x, y)`.
const MIX: i64 = 3;
/// `__cljn-hasheq` operation: `System/identityHashCode` of `x`.
const IDENTITY: i64 = 4;

/// Installs `hash`, `__cljn-hasheq` and `__reify-identity`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "hash", |a| Ok(Value::Int(i64::from(hasheq(one(a)?)))));
    // `__reify` passes each reified map here; the call site gives it its hash
    // identity (`reify_identity.rs`, #1367). Called directly, it is identity.
    install_fn(it, "__reify-identity", |a| one(a).cloned());
    install_fn(it, "__cljn-hasheq", |a| match a {
        [Value::Int(op), x, y] => runtime_hasheq(*op, x, y).map(|h| Value::Int(i64::from(h))),
        _ => Err("hasheq: código de operação não-inteiro".to_string()),
    });
}

/// Hash operation `op` of `x` and `y`, as the runtime computes it.
fn runtime_hasheq(op: i64, x: &Value, y: &Value) -> Result<i32, String> {
    let int = |v: &Value| match v {
        // The low 32 bits of a long, as the runtime's `hash_operand`.
        Value::Int(n) => Ok(*n as u32),
        _ => Err("hasheq: operando não inteiro".to_string()),
    };
    Ok(match op {
        SCALAR => hasheq(x),
        ORDERED_STEP => 31u32.wrapping_mul(int(x)?).wrapping_add(int(y)?) as i32,
        UNORDERED_STEP => int(x)?.wrapping_add(int(y)?) as i32,
        MIX => mix_coll_hash(int(x)?, int(y)?),
        IDENTITY => identity_hash(x),
        _ => return Err("hasheq: código de operação desconhecido".to_string()),
    })
}

#[cfg(test)]
#[path = "../../tests/unit/hashing/mod.rs"]
mod tests;

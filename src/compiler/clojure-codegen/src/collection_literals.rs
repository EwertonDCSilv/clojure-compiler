//! Set and map construction: literals, `hash-set`, `hash-map` and record
//! fields (#1082).
//!
//! Generated code evaluates and roots every item, allocates flat storage and
//! fills it. Unless the keys are distinct compile-time constants, it then
//! calls `cljn_set_unique` or `cljn_map_unique`, which compact repeats: a
//! literal throws the JVM's IllegalArgumentException `Duplicate key: k`, and
//! `hash-set`/`hash-map` keep one entry per key, the last value winning.
//!
//! ABI: the construction functions are defined in runtime/41_hash_sets.c
//! and runtime/42_hash_maps.c and declared in [`crate::runtime_abi`].
//! GC: the filled collection holds every item before the check runs, and the
//! check roots it, so equality may realize lazy keys.

use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::{types, InstBuilder};
use std::collections::HashSet;

/// What construction does with keys that are equal at run time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DuplicateKeys {
    /// A map or set literal throws `Duplicate key: k`, as on the JVM.
    Throw,
    /// `hash-map` and `hash-set` keep one entry per key, the last value
    /// winning.
    LastWins,
}

impl DuplicateKeys {
    /// The raw `literal` argument of the runtime's unique functions.
    fn raw(self) -> i64 {
        match self {
            DuplicateKeys::Throw => 1,
            DuplicateKeys::LastWins => 0,
        }
    }
}

/// Whether `keys` are constants that are pairwise distinct by value, so
/// construction needs no run-time check. Only keywords, strings, quoted
/// symbols, integers, booleans and nil count as constants; any other key,
/// including a float, needs the check.
pub(crate) fn keys_statically_distinct<'a>(keys: impl IntoIterator<Item = &'a Ast>) -> bool {
    let mut seen = HashSet::new();
    keys.into_iter().all(|key| {
        let constant = match key {
            Ast::Keyword(s) => (0, s.clone()),
            Ast::Str(s) => (1, s.clone()),
            Ast::Symbol(s) => (2, s.clone()),
            Ast::Int(i) => (3, i.to_string()),
            Ast::Bool(b) => (4, b.to_string()),
            Ast::Nil => (5, String::new()),
            _ => return false,
        };
        seen.insert(constant)
    })
}

impl FnGen<'_> {
    /// Builds a set of `items` with net-zero shadow-stack depth, handling
    /// repeated items by `duplicates`.
    pub(crate) fn gen_set(
        &mut self,
        items: &[Ast],
        duplicates: DuplicateKeys,
    ) -> Result<CValue, Diagnostic> {
        let mut vals = Vec::with_capacity(items.len());
        for it in items {
            vals.push(self.spill_arg(it)?);
        }
        let n = self.builder.ins().iconst(types::I64, items.len() as i64);
        let s = self.call1(self.rt.set_alloc, n);
        self.gc_popn(items.len());
        // GC: cljn_set_push does not allocate, so the popped items stay valid.
        for iv in &vals {
            self.call_void(self.rt.set_push, &[s, *iv]);
        }
        if keys_statically_distinct(items) {
            return Ok(s);
        }
        let literal = self.builder.ins().iconst(types::I64, duplicates.raw());
        Ok(self.call2(self.rt.set_unique, s, literal))
    }

    /// Builds a map of `pairs` with net-zero shadow-stack depth, handling
    /// repeated keys by `duplicates`.
    pub(crate) fn gen_map(
        &mut self,
        pairs: &[(Ast, Ast)],
        duplicates: DuplicateKeys,
    ) -> Result<CValue, Diagnostic> {
        let mut kvs = Vec::with_capacity(pairs.len() * 2);
        for (k, v) in pairs {
            let kv = self.spill_arg(k)?;
            let vv = self.spill_arg(v)?;
            kvs.push((kv, vv)); // two temporaries per pair
        }
        let n = self.builder.ins().iconst(types::I64, pairs.len() as i64);
        let m = self.call1(self.rt.map_alloc, n);
        self.gc_popn(pairs.len() * 2);
        // GC: cljn_map_set does not allocate, so the popped pairs stay valid.
        for (i, (kv, vv)) in kvs.iter().enumerate() {
            let idx = self.builder.ins().iconst(types::I64, i as i64);
            self.call_void4(self.rt.map_set, m, idx, *kv, *vv);
        }
        if keys_statically_distinct(pairs.iter().map(|(k, _)| k)) {
            return Ok(m);
        }
        let literal = self.builder.ins().iconst(types::I64, duplicates.raw());
        Ok(self.call2(self.rt.map_unique, m, literal))
    }
}

#[cfg(test)]
#[path = "../tests/unit/collection_literals/mod.rs"]
mod tests;

//! Set and map construction: literals, `hash-set`, `hash-map` and record
//! fields (#1082).
//!
//! Generated code evaluates and roots every item, allocates flat storage and
//! fills it. It then calls `cljn_set_unique` or `cljn_map_unique`, which
//! compact repeats unless the keys are distinct compile-time constants: a
//! literal throws the JVM's IllegalArgumentException `Duplicate key: k`, and
//! `hash-set`/`hash-map` keep one entry per key, the last value winning.
//! Sets always take the call, which sorts them into the JVM's iteration
//! order; maps take it to become hash maps, as `hash-map` and literals past
//! [`MAP_ARRAY_MAX`] pairs are on the JVM (#1112).
//!
//! ABI: the construction functions are defined in runtime/41_hash_sets.c
//! and runtime/42_hash_maps.c and declared in [`crate::runtime_abi`].
//! GC: the filled collection holds every item before the check runs, and the
//! check roots it, so equality may realize lazy keys.

use crate::runtime_abi::{gc_effect, GcEffect};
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

/// ABI: `UNIQUE_DISTINCT` of runtime/40_hash_collections.c: the keys are
/// known distinct, so the runtime skips the repeat scan.
const UNIQUE_DISTINCT: i64 = 2;
/// ABI: `UNIQUE_HASH` of runtime/40_hash_collections.c: the result is a hash
/// map whatever its size.
const UNIQUE_HASH: i64 = 4;
/// ABI: `MAP_ARRAY_MAX` of runtime/00_types.c, the most pairs an array map
/// holds before it becomes a hash map.
const MAP_ARRAY_MAX: usize = 8;

/// The representation that construction gives a map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MapLayout {
    /// A map literal: an array map in insertion order up to
    /// [`MAP_ARRAY_MAX`] pairs, a hash map past it, as the JVM's reader builds.
    Literal,
    /// `hash-map`: a hash map whatever its size (#1112).
    Hash,
}

/// The raw flags of the `cljn_map_unique` call that finishes a map of `len`
/// pairs, or `None` when the flat storage is already the result: distinct
/// constant keys (`distinct`) in an array map.
pub(crate) fn map_unique_flags(
    layout: MapLayout,
    duplicates: DuplicateKeys,
    distinct: bool,
    len: usize,
) -> Option<i64> {
    let hash = match layout {
        MapLayout::Literal => len > MAP_ARRAY_MAX,
        MapLayout::Hash => true,
    };
    if distinct && !hash {
        return None;
    }
    Some(set_unique_flags(duplicates, distinct) | if hash { UNIQUE_HASH } else { 0 })
}

/// The raw flags of the `cljn_set_unique` call that finishes every set, which
/// orders its members as the JVM iterates them (#1112).
pub(crate) fn set_unique_flags(duplicates: DuplicateKeys, distinct: bool) -> i64 {
    duplicates.raw() | if distinct { UNIQUE_DISTINCT } else { 0 }
}

impl DuplicateKeys {
    /// The `UNIQUE_THROW` bit of the runtime's unique functions.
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

/// Whether a set literal of `items` can be built once per site (#1477): a
/// non-empty literal of pairwise distinct constants, as `keys_statically_distinct`
/// counts them, such as the quoted class set of a `catch`. The JVM also keeps
/// such a literal as one constant object.
fn cacheable_set(items: &[Ast]) -> bool {
    !items.is_empty() && keys_statically_distinct(items)
}

impl FnGen<'_> {
    /// Builds a set of `items` with net-zero shadow-stack depth, handling
    /// repeated items by `duplicates`. A literal that [`cacheable_set`]
    /// accepts is built on its first evaluation and loaded from its
    /// constant-cache slot afterwards; others are built each time.
    pub(crate) fn gen_set(
        &mut self,
        items: &[Ast],
        duplicates: DuplicateKeys,
    ) -> Result<CValue, Diagnostic> {
        if duplicates == DuplicateKeys::Throw && cacheable_set(items) {
            if let Some(id) = self.next_const.fresh() {
                return self
                    .cached_site(id, |generator| generator.gen_set_build(items, duplicates));
            }
        }
        self.gen_set_build(items, duplicates)
    }

    /// Builds a set of `items` at each evaluation, as [`Self::gen_set`]
    /// describes.
    fn gen_set_build(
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
        // GC: cljn_set_push does not allocate (its `noalloc` in abi.tsv, #1263),
        // so the popped items stay valid.
        debug_assert_eq!(gc_effect("cljn_set_push"), Some(GcEffect::NoAlloc));
        for iv in &vals {
            self.call_void(self.rt.set_push, &[s, *iv]);
        }
        let raw = set_unique_flags(duplicates, keys_statically_distinct(items));
        let flags = self.builder.ins().iconst(types::I64, raw);
        Ok(self.call2(self.rt.set_unique, s, flags))
    }

    /// Builds a map of `pairs` with net-zero shadow-stack depth, handling
    /// repeated keys by `duplicates` and choosing its representation by
    /// `layout`.
    pub(crate) fn gen_map(
        &mut self,
        pairs: &[(Ast, Ast)],
        duplicates: DuplicateKeys,
        layout: MapLayout,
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
        // GC: cljn_map_init does not allocate (its `noalloc` in abi.tsv, #1263),
        // so the popped pairs stay valid, and no safepoint separates it from
        // cljn_map_alloc, so the map is young and needs no write barrier.
        debug_assert_eq!(gc_effect("cljn_map_init"), Some(GcEffect::NoAlloc));
        for (i, (kv, vv)) in kvs.iter().enumerate() {
            let idx = self.builder.ins().iconst(types::I64, i as i64);
            self.call_void4(self.rt.map_init, m, idx, *kv, *vv);
        }
        let distinct = keys_statically_distinct(pairs.iter().map(|(k, _)| k));
        let Some(raw) = map_unique_flags(layout, duplicates, distinct, pairs.len()) else {
            return Ok(m);
        };
        let flags = self.builder.ins().iconst(types::I64, raw);
        Ok(self.call2(self.rt.map_unique, m, flags))
    }
}

#[cfg(test)]
#[path = "../tests/unit/collection_literals/mod.rs"]
mod tests;

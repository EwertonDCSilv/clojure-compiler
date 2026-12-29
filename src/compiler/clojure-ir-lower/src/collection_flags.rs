//! Raw flags of the `cljn_set_unique` and `cljn_map_unique` calls that finish
//! a hash collection (#1435), computed as the direct path computes them, so
//! both paths build the same collection.

use clojure_analyzer::Ast;
use std::collections::BTreeSet;

/// ABI: `UNIQUE_THROW` of runtime/40_hash_collections.c: a repeated key throws.
const UNIQUE_THROW: i64 = 1;
/// ABI: `UNIQUE_DISTINCT` of runtime/40_hash_collections.c: the keys are
/// known distinct, so the runtime skips the repeat scan.
const UNIQUE_DISTINCT: i64 = 2;
/// ABI: `UNIQUE_HASH` of runtime/40_hash_collections.c: the result is a hash
/// map whatever its size.
const UNIQUE_HASH: i64 = 4;
/// ABI: `MAP_ARRAY_MAX` of runtime/00_types.c, the most pairs an array map
/// holds before it becomes a hash map.
const MAP_ARRAY_MAX: usize = 8;

/// How a collection treats a repeated key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Duplicates {
    /// A literal (`#{}`, `{}`) throws `Duplicate key`.
    Throw,
    /// `hash-set` and `hash-map` keep one entry, the last value winning.
    LastWins,
}

/// Which map a construction produces.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MapKind {
    /// A `{}` literal: an array map up to [`MAP_ARRAY_MAX`] pairs.
    Literal,
    /// `hash-map`: always a hash map.
    Hash,
    /// The field map of a record: an array map of any size.
    Fields,
}

/// The flags of the `cljn_set_unique` call that finishes every set.
pub(crate) fn set_flags(duplicates: Duplicates, members: &[Ast]) -> i64 {
    unique_flags(duplicates, statically_distinct(members.iter()))
}

/// The flags of the `cljn_map_unique` call that finishes a map of `keys`, or
/// `None` when an array map of distinct constant keys needs no such call.
pub(crate) fn map_flags(kind: MapKind, duplicates: Duplicates, keys: &[&Ast]) -> Option<i64> {
    let hash = match kind {
        MapKind::Literal => keys.len() > MAP_ARRAY_MAX,
        MapKind::Hash => true,
        MapKind::Fields => false,
    };
    let distinct = statically_distinct(keys.iter().copied());
    if distinct && !hash {
        return None;
    }
    Some(unique_flags(duplicates, distinct) | if hash { UNIQUE_HASH } else { 0 })
}

/// The duplicate and distinctness bits shared by sets and maps.
fn unique_flags(duplicates: Duplicates, distinct: bool) -> i64 {
    let throw = match duplicates {
        Duplicates::Throw => UNIQUE_THROW,
        Duplicates::LastWins => 0,
    };
    throw | if distinct { UNIQUE_DISTINCT } else { 0 }
}

/// Whether `keys` are constants that are pairwise distinct by value. Only
/// keywords, strings, symbols, integers, booleans, and nil count as constants;
/// any other key, a float included, needs the run-time check.
fn statically_distinct<'a>(keys: impl Iterator<Item = &'a Ast>) -> bool {
    let mut seen = BTreeSet::new();
    keys.into_iter().all(|key| {
        let constant = match key {
            Ast::Keyword(text) => (0, text.clone()),
            Ast::Str(text) => (1, text.clone()),
            Ast::Symbol(text) => (2, text.clone()),
            Ast::Int(value) => (3, value.to_string()),
            Ast::Bool(value) => (4, value.to_string()),
            Ast::Nil => (5, String::new()),
            _ => return false,
        };
        seen.insert(constant)
    })
}

#[cfg(test)]
#[path = "../tests/unit/collection_flags/mod.rs"]
mod tests;

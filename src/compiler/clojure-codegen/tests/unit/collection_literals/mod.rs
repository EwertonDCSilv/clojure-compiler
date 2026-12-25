//! Unit tests for collection_literals.rs.

use super::*;

fn kw(name: &str) -> Ast {
    Ast::Keyword(name.to_owned())
}

#[test]
fn distinct_constant_keys_need_no_check() {
    let keys = [
        kw("a"),
        Ast::Str("a".to_owned()),
        Ast::Symbol("a".to_owned()),
        Ast::Int(1),
        Ast::Bool(true),
        Ast::Nil,
    ];
    assert!(keys_statically_distinct(&keys));
    assert!(keys_statically_distinct(&[]));
}

#[test]
fn repeated_constant_keys_need_the_check() {
    assert!(!keys_statically_distinct(&[kw("k"), kw("k")]));
    assert!(!keys_statically_distinct(&[Ast::Int(1), Ast::Int(1)]));
}

#[test]
fn computed_and_float_keys_need_the_check() {
    assert!(!keys_statically_distinct(&[kw("a"), Ast::Local(0)]));
    assert!(!keys_statically_distinct(&[Ast::Float(1.0)]));
}

#[test]
fn the_raw_policy_matches_the_runtime_literal_flag() {
    assert_eq!(DuplicateKeys::Throw.raw(), 1);
    assert_eq!(DuplicateKeys::LastWins.raw(), 0);
}

#[test]
fn small_literal_and_field_maps_with_distinct_keys_skip_the_call() {
    let throw = DuplicateKeys::Throw;
    assert_eq!(map_unique_flags(MapLayout::Literal, throw, true, 8), None);
    assert_eq!(
        map_unique_flags(MapLayout::Fields, DuplicateKeys::LastWins, true, 20),
        None
    );
    assert_eq!(
        map_unique_flags(MapLayout::Literal, throw, false, 2),
        Some(1)
    );
}

#[test]
fn hash_maps_and_large_literals_become_hash_maps() {
    let last = DuplicateKeys::LastWins;
    assert_eq!(map_unique_flags(MapLayout::Hash, last, true, 0), Some(6));
    assert_eq!(map_unique_flags(MapLayout::Hash, last, false, 3), Some(4));
    assert_eq!(
        map_unique_flags(MapLayout::Literal, DuplicateKeys::Throw, true, 9),
        Some(7)
    );
}

#[test]
fn every_set_takes_the_ordering_call() {
    assert_eq!(set_unique_flags(DuplicateKeys::Throw, true), 3);
    assert_eq!(set_unique_flags(DuplicateKeys::LastWins, false), 0);
}

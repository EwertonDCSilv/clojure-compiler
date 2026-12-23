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

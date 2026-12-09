//! Unit tests for constants.rs.

use super::*;

#[test]
fn named_literals_share_one_slot_per_kind_and_text() {
    let sites = ConstSites::default();
    let vector = sites.fresh();
    let a = sites.named(NamedKind::Keyword, "a");
    assert_eq!(vector, Some(0));
    assert_eq!(a, Some(1));
    assert_eq!(sites.named(NamedKind::Keyword, "a"), a);
    assert_eq!(sites.named(NamedKind::Symbol, "a"), Some(2));
    assert_eq!(sites.named(NamedKind::Keyword, "ns/a"), Some(3));
    assert_eq!(sites.fresh(), Some(4));
}

#[test]
fn a_full_cache_reserves_no_slot() {
    let sites = ConstSites::default();
    for _ in 0..CONST_CACHE_MAX {
        assert!(sites.fresh().is_some());
    }
    assert_eq!(sites.fresh(), None);
    assert_eq!(sites.named(NamedKind::Keyword, "late"), None);
}

#[test]
fn char_immediate_matches_the_runtime_tagging() {
    // MK_CHAR(cp) in runtime/00_types.c: (cp << 3) | 4.
    assert_eq!(char_immediate(97), Some((97 << 3) | 4));
    assert_eq!(char_immediate(0), Some(4));
    assert_eq!(char_immediate(0x10FFFF), Some((0x10FFFF << 3) | 4));
    assert_eq!(char_immediate(0x110000), None);
    assert_eq!(char_immediate(-1), None);
}

#[test]
fn char_literal_folds_only_a_single_literal_code_point() {
    assert_eq!(char_literal(&[Ast::Int(47)]), Some((47 << 3) | 4));
    assert_eq!(char_literal(&[Ast::Local(0)]), None);
    assert_eq!(char_literal(&[Ast::Int(0x110000)]), None);
    assert_eq!(char_literal(&[]), None);
}

#[test]
fn type_test_tags_cover_exactly_the_inline_type_tests() {
    use clojure_analyzer::{HostObjectOp, Prim, QueryOp};
    assert_eq!(
        type_test_tags(Prim::Query(QueryOp::PersistentVectorP)),
        Some(&[T_VEC][..])
    );
    assert_eq!(type_test_tags(Prim::MapP), Some(&MAP_TYPES[..]));
    assert_eq!(
        type_test_tags(Prim::HostObject(HostObjectOp::IsHost)),
        Some(&[T_HOST][..])
    );
    // Runtime-call predicates keep their calls.
    assert_eq!(type_test_tags(Prim::VectorP), None);
    assert_eq!(type_test_tags(Prim::HostObject(HostObjectOp::Class)), None);
}

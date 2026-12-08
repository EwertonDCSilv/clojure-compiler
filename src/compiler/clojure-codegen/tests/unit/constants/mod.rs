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

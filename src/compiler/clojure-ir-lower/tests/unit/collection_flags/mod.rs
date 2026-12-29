//! Unit tests of the uniqueness flags of hash collections (#1435) and record
//! field maps (#504).

use super::*;

#[test]
fn distinct_constant_keys_skip_the_scan() {
    let keys = [Ast::Keyword("a".into()), Ast::Str("a".into()), Ast::Nil];
    assert_eq!(set_flags(Duplicates::LastWins, &keys), UNIQUE_DISTINCT);
    let repeated = [Ast::Int(1), Ast::Int(1)];
    assert_eq!(set_flags(Duplicates::Throw, &repeated), UNIQUE_THROW);
    assert_eq!(set_flags(Duplicates::Throw, &[Ast::Float(1.0)]), 1);
}

#[test]
fn a_small_literal_map_of_distinct_keys_needs_no_unique_call() {
    let a = Ast::Keyword("a".into());
    let local = Ast::Local(0);
    assert_eq!(map_flags(MapKind::Literal, Duplicates::Throw, &[&a]), None);
    assert_eq!(
        map_flags(MapKind::Literal, Duplicates::Throw, &[&local]),
        Some(UNIQUE_THROW)
    );
    assert_eq!(
        map_flags(MapKind::Hash, Duplicates::LastWins, &[&a]),
        Some(UNIQUE_DISTINCT | UNIQUE_HASH)
    );
    let many: Vec<Ast> = (0..9).map(Ast::Int).collect();
    let keys: Vec<&Ast> = many.iter().collect();
    assert_eq!(
        map_flags(MapKind::Literal, Duplicates::Throw, &keys),
        Some(UNIQUE_THROW | UNIQUE_DISTINCT | UNIQUE_HASH)
    );
}

#[test]
fn a_record_field_map_stays_an_array_map_of_any_size() {
    let names: Vec<Ast> = (0..9).map(|i| Ast::Keyword(format!("f{i}"))).collect();
    let keys: Vec<&Ast> = names.iter().collect();
    assert_eq!(
        map_flags(MapKind::Fields, Duplicates::LastWins, &keys),
        None
    );
    let repeated = [&names[0], &names[0]];
    assert_eq!(
        map_flags(MapKind::Fields, Duplicates::LastWins, &repeated),
        Some(0)
    );
}

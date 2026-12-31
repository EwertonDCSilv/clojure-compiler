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
fn small_literal_maps_with_distinct_keys_skip_the_call() {
    let throw = DuplicateKeys::Throw;
    assert_eq!(map_unique_flags(MapLayout::Literal, throw, true, 8), None);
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

/// The CLIF text of `main` for the set literal of `items`, in a `let` that
/// binds local 0 to 7.
fn set_literal_clif(items: Vec<Ast>) -> String {
    literal_clif(Ast::SetLit(items))
}

/// The CLIF text of `main` for `literal`, in a `let` that binds local 0 to 7.
fn literal_clif(literal: Ast) -> String {
    use crate::runtime_imports::capture_clif;
    use crate::{compile_program, CodegenOptions};
    let program = clojure_analyzer::Program {
        functions: Vec::new(),
        main_body: vec![Ast::Let {
            slots: vec![(0, Ast::Int(7))],
            body: Box::new(literal),
        }],
        main_local_count: 1,
        global_count: 0,
    };
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    compiled.expect("compiles");
    texts.last().expect("main is defined last").clone()
}

/// A set literal of constants, such as the class set of a `catch`, is built
/// once and kept in its constant-cache slot (#1477): its construction sits
/// behind one more branch, on the loaded slot, than a set with a computed
/// item, which is built at each evaluation.
#[test]
fn constant_set_literals_are_built_once_per_site() {
    let constant = set_literal_clif(vec![Ast::Int(1), Ast::Int(2), Ast::Nil]);
    let computed = set_literal_clif(vec![Ast::Int(1), Ast::Local(0)]);
    let branches = |clif: &str| clif.matches("brif").count();
    assert_eq!(branches(&constant), branches(&computed) + 1, "{constant}");
}

/// A vector literal of keywords, such as the field keys of a record, is built
/// once and kept in its constant-cache slot (ADR-0036, #1177), as a vector of
/// immediates is.
#[test]
fn keyword_vector_literals_are_built_once_per_site() {
    let keyword = |name: &str| Ast::Keyword(name.to_owned());
    let constant = literal_clif(Ast::VecLit(vec![keyword("x"), keyword("y")]));
    let computed = literal_clif(Ast::VecLit(vec![keyword("x"), keyword("y"), Ast::Local(0)]));
    let branches = |clif: &str| clif.matches("brif").count();
    assert_eq!(branches(&constant), branches(&computed) + 1, "{constant}");
}

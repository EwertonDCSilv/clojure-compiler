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

#[test]
fn only_callback_only_core_functions_hide_their_function_argument() {
    for name in [
        "clojure_core__reduce",
        "clojure_core__reduce-kv",
        "clojure_core__mapv",
        "clojure_core__filterv",
        "clojure_core__some",
        "clojure_core__every?",
    ] {
        assert!(hides_function_argument(name), "{name}");
    }
    // `map` keeps its function in a lazy seq; user functions may return it.
    for name in [
        "clojure_core__map",
        "clojure_core__comp",
        "user__reduce",
        "reduce",
    ] {
        assert!(!hides_function_argument(name), "{name}");
    }
}

#[test]
fn function_values_share_one_slot_per_function() {
    let sites = ConstSites::default();
    let add = sites.function("user__add");
    assert_eq!(add, Some(0));
    assert_eq!(sites.function("user__add"), add);
    // A keyword spelled like the function is a different value.
    assert_eq!(sites.named(NamedKind::Keyword, "user__add"), Some(1));
    assert_eq!(sites.function("__lambda_3"), Some(2));
}

#[test]
fn fixnum_literal_equals_its_fixnum_and_its_byte() {
    assert_eq!(
        fixnum_literal_equals(0),
        Some(FixnumLiteralEquals {
            fixnum: 1,
            byte: Some(14)
        })
    );
    // MK_BYTE(-1) keeps the low payload byte 0xFF.
    assert_eq!(
        fixnum_literal_equals(-1),
        Some(FixnumLiteralEquals {
            fixnum: -1,
            byte: Some(0xFF0 | 14)
        })
    );
    assert_eq!(
        fixnum_literal_equals(127).unwrap().byte,
        Some((127 << 4) | 14)
    );
    assert_eq!(
        fixnum_literal_equals(-128).unwrap().byte,
        Some((0x80 << 4) | 14)
    );
}

#[test]
fn fixnum_literal_outside_the_byte_range_has_no_byte() {
    assert_eq!(fixnum_literal_equals(128).unwrap().byte, None);
    assert_eq!(fixnum_literal_equals(-129).unwrap().byte, None);
    assert_eq!(
        fixnum_literal_equals(FIX_MAX).unwrap().fixnum,
        (FIX_MAX << 1) | 1
    );
}

#[test]
fn integer_outside_the_fixnum_range_is_not_a_literal() {
    assert_eq!(fixnum_literal_equals(FIX_MAX + 1), None);
    assert_eq!(fixnum_literal_equals(FIX_MIN - 1), None);
    assert_eq!(fixnum_literal_equals(i64::MIN), None);
}

#[test]
fn vector_access_accepts_persistent_and_transient_layouts() {
    assert_eq!(VECTOR_LAYOUT_TYPES, [5, 17]);
}

#[test]
fn program_strings_include_protocol_missing_method_messages() {
    let stub = clojure_analyzer::Function {
        span: None,
        name: "hello".into(),
        methods: vec![],
        local_count: 0,
        is_lambda: false,
        dispatch: Dispatch::Protocol {
            mid: 1,
            missing: "No implementation of method: :hello".into(),
        },
    };
    let program = Program {
        functions: vec![stub],
        main_body: vec![Ast::Str("done".into()), Ast::Keyword("k".into())],
        main_local_count: 0,
        global_count: 0,
    };
    assert_eq!(
        program_strings(&program),
        ["No implementation of method: :hello", "done", "k"]
    );
}

#[test]
fn program_strings_of_an_empty_program_are_empty() {
    let program = Program {
        functions: vec![],
        main_body: vec![],
        main_local_count: 0,
        global_count: 0,
    };
    assert!(program_strings(&program).is_empty());
}

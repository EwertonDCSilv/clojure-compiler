//! Unit tests for reader_conditional.rs.

use super::*;
use crate::read_all;

/// Reads `source` and prints its forms as `clojure-native read` does.
fn printed(source: &str) -> String {
    let forms = read_all(0, source).unwrap();
    forms
        .iter()
        .map(|f| f.node.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reads `source` and returns the first diagnostic's code and byte range.
fn first_error(source: &str) -> (&'static str, u32, u32) {
    let error = read_all(0, source).unwrap_err().items.remove(0);
    let span = error.span.expect("reader diagnostics carry a span");
    (error.code, span.start, span.end)
}

#[test]
fn native_features_and_default_match_in_source_order() {
    assert!(is_native_feature("cljn"));
    assert!(is_native_feature("clj"));
    assert!(is_native_feature("default"));
    assert!(!is_native_feature("cljs"));
    let cases = [
        ("#?(:cljn 1 :clj 2)", "1"),
        ("#?(:clj 2 :cljn 1)", "2"),
        ("#?(:cljs 1 :default 2)", "2"),
        ("#?(:default 1 :clj 2)", "1"),
        ("#?(:a/clj 1 :clj 2)", "2"),
        ("#?(:clj 1 :x)", "1"),
        ("#?(:clj 1 2 3)", "1"),
        ("#?(:clj 1 :else 2)", "1"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
}

#[test]
fn no_matching_branch_reads_as_nothing() {
    let cases = [
        ("#?(:cljs 1)", ""),
        ("#?()", ""),
        ("#?(:cljs)", ""),
        ("[1 #?(:cljs 2) 3]", "[1 3]"),
        ("(+ 1 #?(:cljs 2))", "(+ 1)"),
        ("'#?(:cljs 1) x", "(quote x)"),
        ("#?(:cljs 1) 2", "2"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
}

#[test]
fn splicing_inserts_the_forms_into_the_enclosing_collection() {
    let cases = [
        ("[#?@(:clj [1 2]) 3]", "[1 2 3]"),
        ("(#?@(:clj (1 2)))", "(1 2)"),
        ("{#?@(:clj [:a 1])}", "{:a 1}"),
        ("[#?@(:clj [])]", "[]"),
        ("[#?@(:clj ^:m [1 2])]", "[1 2]"),
        ("[#?(:clj #?@(:clj [1 2]))]", "[1]"),
        ("[#?@ (:clj [1])]", "[1]"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
}

#[test]
fn separators_but_not_comments_may_precede_the_list() {
    assert_eq!(printed("#?\n(:clj 1)"), "1");
    assert_eq!(printed("#?,(:clj 1)"), "1");
    assert_eq!(printed("#?(#_:a :clj 1 #_x)"), "1");
    assert_eq!(first_error("#? ;c\n(:clj 1)"), ("E0041", 0, 3));
    assert_eq!(first_error("[#? @(:clj [1])]"), ("E0041", 1, 4));
    assert_eq!(first_error("#?[:clj 1]"), ("E0041", 0, 2));
}

#[test]
fn unselected_branches_are_read_under_suppression() {
    let cases = [
        ("#?(:cljs #js {:a 1} :clj 3)", "3"),
        ("#?(:cljs #my.R{:a 1} :clj 3)", "3"),
        ("#?(:clj 1 :cljs #foo/bar 2)", "1"),
        ("#?(:cljs #?(:clj 1) :clj 2)", "2"),
        ("#?(:cljs ~@x :clj 3)", "3"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
    assert_eq!(first_error("#?(:cljs #=(+ 1 2) :clj 1)").0, "E0032");
    assert_eq!(first_error("#?(:cljs ##Foo :clj 1)").0, "E0030");
    assert_eq!(first_error("#foo/bar 1").0, "E0034");
}

#[test]
fn placeholders_of_unselected_branches_count_toward_the_arity() {
    assert_eq!(printed("#(+ #?(:cljs %2) 1)"), "(fn* [%1 %2] (+ 1))");
}

#[test]
fn malformed_conditionals_are_e0041() {
    let cases = [
        ("#?(1 2)", 3, 4),
        ("#?(nil 1)", 3, 6),
        ("#?(:else 1)", 3, 8),
        ("#?(:none 1)", 3, 8),
        ("#?(:cljs 1 :else 2)", 11, 16),
        ("#?(:clj)", 3, 7),
        ("[#?(:clj)]", 4, 8),
        ("#?(:clj #_1)", 3, 7),
    ];
    for (source, start, end) in cases {
        assert_eq!(first_error(source), ("E0041", start, end), "{source:?}");
    }
}

#[test]
fn invalid_splicing_is_e0042() {
    assert_eq!(first_error("#?@(:clj [1 2])"), ("E0042", 0, 15));
    assert_eq!(first_error("[#?@(:clj {:a 1})]"), ("E0042", 1, 17));
    assert_eq!(first_error("[#?@(:clj 1)]"), ("E0042", 1, 12));
    assert_eq!(first_error("[#?@(:cljs [1] :clj #{2})]"), ("E0042", 1, 25));
}

#[test]
fn unclosed_or_mismatched_conditionals_keep_the_collection_codes() {
    assert_eq!(first_error("#?(:clj 1"), ("E0004", 0, 9));
    assert_eq!(first_error("#?(:cljs (1 2 :clj 1)").0, "E0004");
    assert_eq!(first_error("#?(:cljs 1]"), ("E0005", 0, 11));
    assert_eq!(first_error("#?"), ("E0033", 0, 2));
    assert_eq!(first_error("#?@"), ("E0033", 0, 3));
}

#[test]
fn a_selected_form_keeps_its_span() {
    let forms = read_all(0, "#?(:cljs 1 :clj [2])").unwrap();
    assert_eq!((forms[0].span.start, forms[0].span.end), (16, 19));
}

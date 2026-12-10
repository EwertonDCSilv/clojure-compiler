//! Unit tests for namespaced_map.rs.

use crate::{read_all, read_all_with_context, ReaderContext, Resolver};

/// Reads `source` in the namespace `app`, where `s` aliases `clojure.string`,
/// and prints its forms as `clojure-native read` does.
fn printed(source: &str) -> String {
    let resolver = Resolver::new("app").with_alias("s", "clojure.string");
    let forms = read_all_with_context(0, source, ReaderContext::Resolved(&resolver)).unwrap();
    forms
        .iter()
        .map(|f| f.node.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reads `source` in the same context and returns the first diagnostic's code
/// and byte range.
fn first_error(source: &str) -> (&'static str, u32, u32) {
    let resolver = Resolver::new("app").with_alias("s", "clojure.string");
    let error = read_all_with_context(0, source, ReaderContext::Resolved(&resolver))
        .unwrap_err()
        .items
        .remove(0);
    let span = error.span.expect("reader diagnostics carry a span");
    (error.code, span.start, span.end)
}

#[test]
fn explicit_namespace_qualifies_simple_keyword_and_symbol_keys() {
    let cases = [
        ("#:p{:a 1}", "{:p/a 1}"),
        ("#:p{:a 1 b 2}", "{:p/a 1, p/b 2}"),
        ("#:a.b{:c 1}", "{:a.b/c 1}"),
        ("#:p{}", "{}"),
        ("#:p {:a 1}", "{:p/a 1}"),
        ("#:p,{:a 1}", "{:p/a 1}"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
}

#[test]
fn qualified_underscore_and_other_keys_follow_the_jvm() {
    let cases = [
        ("#:p{:q/a 1}", "{:q/a 1}"),
        ("#:p{:_/a 1 _/b 2}", "{:a 1, b 2}"),
        ("#:p{\"a\" 1 2 3 nil 4}", "{\"a\" 1, 2 3, nil 4}"),
        ("#:p{::a 1}", "{:app/a 1}"),
        ("#:p{:a :b}", "{:p/a :b}"),
        ("#:p{:a {:b 1}}", "{:p/a {:b 1}}"),
        ("#:p{:a #:q{:b 1}}", "{:p/a {:q/b 1}}"),
        ("#:^:m p{:a 1}", "{:p/a 1}"),
        ("#:p{^:m k 1}", "{p/k 1}"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
}

#[test]
fn auto_resolved_maps_use_the_current_namespace_or_an_alias() {
    let cases = [
        ("#::{:a 1}", "{:app/a 1}"),
        ("#:: {:a 1}", "{:app/a 1}"),
        ("#::s{:a 1}", "{:clojure.string/a 1}"),
        ("#::s {b 1}", "{clojure.string/b 1}"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
}

#[test]
fn missing_or_invalid_namespaces_are_e0039() {
    let cases = [
        ("#:{:a 1}", 0, 2),
        ("#: p{:a 1}", 0, 2),
        ("#:p/q{:a 1}", 0, 5),
        ("#:1{:a 1}", 0, 3),
        ("#:nil{:a 1}", 0, 5),
        ("#::s/t{:a 1}", 0, 6),
        ("#::\"s\"{:a 1}", 0, 6),
        ("#:: [1]", 0, 3),
    ];
    for (source, start, end) in cases {
        assert_eq!(first_error(source), ("E0039", start, end), "{source:?}");
    }
}

#[test]
fn a_namespace_without_a_following_map_is_e0040() {
    let cases = [
        ("#:p [1]", 0, 4),
        ("#:p:a", 0, 5),
        ("#::s 1", 0, 5),
        ("#:p ;c\n{:a 1}", 0, 4),
    ];
    for (source, start, end) in cases {
        assert_eq!(first_error(source), ("E0040", start, end), "{source:?}");
    }
}

#[test]
fn map_contents_keep_the_map_diagnostics() {
    assert_eq!(first_error("#:p{:a}"), ("E0006", 0, 7));
    assert_eq!(first_error("#:p{:a 1 :p/a 2}").0, "E0031");
    assert_eq!(first_error("#:p{:a 1").0, "E0004");
    assert_eq!(first_error("#:"), ("E0033", 0, 2));
    assert_eq!(first_error("#::"), ("E0033", 0, 3));
}

#[test]
fn auto_resolution_needs_a_known_alias_and_a_reader_context() {
    assert_eq!(first_error("#::zz{:a 1}"), ("E0024", 0, 5));
    let error = read_all(0, "#::{:a 1}").unwrap_err().items.remove(0);
    assert_eq!(error.code, "E0023");
    assert_eq!(
        read_all(0, "#:p{:a 1}").unwrap()[0].node.to_string(),
        "{:p/a 1}"
    );
}

#[test]
fn the_map_spans_the_whole_literal() {
    let forms = read_all(0, " #:p {:a 1} ").unwrap();
    assert_eq!((forms[0].span.start, forms[0].span.end), (1, 11));
}

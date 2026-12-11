//! Unit tests for record_literal.rs.

use super::*;
use crate::read_all;

/// Reads `source` and prints its forms as `clojure-native read` does.
fn printed(source: &str) -> String {
    read_all(0, source)
        .unwrap()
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
fn class_name_maps_to_the_factory_of_its_demunged_namespace() {
    let positional = factory_name("my_app.rec.Point", Body::Positional);
    assert_eq!(positional, Some(Name::qualified("my-app.rec", "->Point")));
    let keyed = factory_name("a.B", Body::Keyed);
    assert_eq!(keyed, Some(Name::qualified("a", "map->B")));
}

#[test]
fn class_name_needs_a_package_and_a_simple_name() {
    for class in ["a.", ".A", "a..B", "a.b."] {
        assert_eq!(factory_name(class, Body::Positional), None, "{class:?}");
    }
}

#[test]
fn vector_body_calls_the_positional_factory_with_quoted_arguments() {
    let cases = [
        ("#a_b.c.P[1 x]", "(a-b.c/->P (quote 1) (quote x))"),
        ("#a.P[(inc 1) [y]]", "(a/->P (quote (inc 1)) (quote [y]))"),
        ("#a.Unit[]", "(a/->Unit)"),
        ("# a.P ,[1]", "(a/->P (quote 1))"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
}

#[test]
fn map_body_calls_the_map_factory_with_the_quoted_map() {
    assert_eq!(printed("#a.P{:k v}"), "(a/map->P (quote {:k v}))");
    assert_eq!(printed("#a.P{}"), "(a/map->P (quote {}))");
}

#[test]
fn literal_spans_the_whole_constructor() {
    let forms = read_all(0, "[#a.P[1]]").unwrap();
    let clojure_syntax::Form::Vector(items) = &forms[0].node else {
        panic!("expected a vector");
    };
    assert_eq!((items[0].span.start, items[0].span.end), (1, 8));
}

#[test]
fn other_bodies_are_rejected_over_the_tag() {
    for (source, end) in [
        ("#a.P (1)", 4),
        ("#a.P 1", 4),
        ("#a.P #{1}", 4),
        ("#my.Type :k", 8),
    ] {
        assert_eq!(first_error(source), ("E0043", 0, end), "{source:?}");
    }
}

#[test]
fn map_body_keys_must_be_keywords() {
    assert_eq!(first_error("#a.P{\"k\" 1}"), ("E0043", 5, 8));
    assert_eq!(first_error("#a.P{:a 1 b 2}"), ("E0043", 10, 11));
}

#[test]
fn class_name_without_package_or_with_namespace_is_rejected() {
    for (source, end) in [("#a/b.C [1]", 6), ("#a. [1]", 3), ("#.A [1]", 3)] {
        assert_eq!(first_error(source), ("E0035", 0, end), "{source:?}");
    }
}

#[test]
fn unselected_reader_conditional_branch_keeps_the_literal_unread() {
    assert_eq!(printed("#?(:cljs #a.P (1) :default 2)"), "2");
}

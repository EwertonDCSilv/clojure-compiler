//! Unit tests for tagged_literal.rs.

use super::*;
use crate::read_all;

/// Reads `source` and returns the first diagnostic's code and byte range.
fn first_error(source: &str) -> (String, u32, u32) {
    let error = read_all(0, source).unwrap_err().items.remove(0);
    let span = error.span.expect("reader diagnostics carry a span");
    (error.code.to_string(), span.start, span.end)
}

#[test]
fn classifies_tags_by_their_name_component() {
    assert_eq!(tag_kind(&Name::simple("app")), TagKind::Custom);
    assert_eq!(tag_kind(&Name::qualified("app", "id")), TagKind::Custom);
    assert_eq!(tag_kind(&Name::qualified("a.b", "c")), TagKind::Custom);
    assert_eq!(tag_kind(&Name::simple("inst")), TagKind::DefaultReader);
    assert_eq!(tag_kind(&Name::simple("uuid")), TagKind::DefaultReader);
    assert_eq!(tag_kind(&Name::qualified("x", "inst")), TagKind::Custom);
    assert_eq!(tag_kind(&Name::simple("my.Type")), TagKind::Record);
    assert_eq!(tag_kind(&Name::qualified("a", "b.c")), TagKind::Record);
}

#[test]
fn unknown_tag_is_reported_over_the_complete_tag() {
    let cases = [
        ("#foo 1", 0, 4),
        ("#app/id 1", 0, 7),
        ("#a.b/c 1", 0, 6),
        ("#inst \"2026-01-01\"", 0, 5),
        ("#uuid \"x\"", 0, 5),
        ("[1 #foo [2]]", 3, 7),
    ];
    for (source, start, end) in cases {
        assert_eq!(
            first_error(source),
            ("E0034".into(), start, end),
            "{source:?}"
        );
    }
}

#[test]
fn trivia_between_dispatch_and_tag_is_allowed() {
    assert_eq!(first_error("# foo 1"), ("E0034".into(), 0, 5));
    assert_eq!(first_error("# ;c\nfoo 1"), ("E0034".into(), 0, 8));
    assert_eq!(first_error("#foo ;c\n 1"), ("E0034".into(), 0, 4));
}

#[test]
fn dotted_tag_is_a_record_constructor() {
    for (source, end) in [("#my.Type [1]", 8), ("#x.Y{:a 1}", 4), ("#a/b.c 1", 6)] {
        assert_eq!(first_error(source), ("E0035".into(), 0, end), "{source:?}");
    }
}

#[test]
fn non_symbol_tag_is_rejected_before_its_value() {
    for (source, end) in [
        ("#1 2", 2),
        ("#1", 2),
        ("#[1] 2", 4),
        ("#nil 1", 4),
        ("#\\a 1", 3),
    ] {
        let (code, start, stop) = first_error(source);
        assert_eq!(
            (code.as_str(), start, stop),
            ("E0014", 0, end),
            "{source:?}"
        );
    }
}

#[test]
fn namespaced_map_prefix_is_not_read_as_a_tag() {
    for source in ["#:a{:b 1}", "#:", "#::{:b 1}"] {
        assert_eq!(first_error(source), ("E0014".into(), 0, 2), "{source:?}");
    }
}

#[test]
fn missing_value_reports_the_tag_at_end_of_file() {
    for (source, end) in [("#foo", 4), ("#foo ;c\n", 4), ("#my.Type", 8), ("#inst", 5)] {
        assert_eq!(first_error(source), ("E0033".into(), 0, end), "{source:?}");
    }
    let error = read_all(0, "#foo").unwrap_err().items.remove(0);
    assert!(error.message.contains("`#foo`"), "{}", error.message);
}

#[test]
fn value_errors_come_before_the_tag_error() {
    // Clojure reads the value first, so the inner tag is reported.
    assert_eq!(first_error("#foo #bar 1"), ("E0034".into(), 5, 9));
    assert_eq!(first_error("#foo {:a}"), ("E0006".into(), 5, 9));
    assert_eq!(first_error("[#foo]").0, "E0003");
}

#[test]
fn messages_name_the_tag_and_its_category() {
    let message = |source| read_all(0, source).unwrap_err().items.remove(0).message;
    assert!(message("#app/id 1").contains("`#app/id`"));
    assert!(message("#my.Type [1]").contains("`#my.Type`"));
    assert!(message("#1 2").contains("símbolo"));
}

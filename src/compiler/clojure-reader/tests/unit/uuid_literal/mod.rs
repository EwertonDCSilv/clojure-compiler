//! Unit tests for uuid_literal.rs.

use super::*;
use crate::read_all;

/// Reads `source` and returns the first diagnostic's code and byte range.
fn first_error(source: &str) -> (String, u32, u32) {
    let error = read_all(0, source).unwrap_err().items.remove(0);
    let span = error.span.expect("reader diagnostics carry a span");
    (error.code.to_string(), span.start, span.end)
}

/// Reads `source` and prints its single form.
fn printed(source: &str) -> String {
    let forms = read_all(0, source).unwrap();
    assert_eq!(forms.len(), 1, "{source:?}");
    forms[0].node.to_string()
}

#[test]
fn canonical_text_round_trips_in_lower_case() {
    for (text, canonical) in [
        (
            "550e8400-e29b-41d4-a716-446655440000",
            "550e8400-e29b-41d4-a716-446655440000",
        ),
        (
            "550E8400-E29B-41D4-A716-446655440000",
            "550e8400-e29b-41d4-a716-446655440000",
        ),
        (
            "00000000-0000-0000-0000-000000000000",
            "00000000-0000-0000-0000-000000000000",
        ),
        (
            "ffffffff-ffff-ffff-ffff-ffffffffffff",
            "ffffffff-ffff-ffff-ffff-ffffffffffff",
        ),
    ] {
        assert_eq!(canonical_uuid(text).as_deref(), Ok(canonical), "{text:?}");
    }
}

#[test]
fn short_groups_are_zero_padded_as_the_jdk_does() {
    for (text, canonical) in [
        ("1-2-3-4-5", "00000001-0002-0003-0004-000000000005"),
        ("+1-2-3-4-5", "00000001-0002-0003-0004-000000000005"),
        (
            "1-1-1-1-1234567890123",
            "00000001-0001-0001-0001-234567890123",
        ),
    ] {
        assert_eq!(canonical_uuid(text).as_deref(), Ok(canonical), "{text:?}");
    }
}

#[test]
fn wide_groups_keep_their_low_bits_as_the_jdk_does() {
    for (text, canonical) in [
        ("123456789-1-1-1-1", "23456789-0001-0001-0001-000000000001"),
        ("1-12345-1-1-1", "00000001-2345-0001-0001-000000000001"),
    ] {
        assert_eq!(canonical_uuid(text).as_deref(), Ok(canonical), "{text:?}");
    }
}

#[test]
fn malformed_text_is_rejected_with_its_reason() {
    for (text, error) in [
        ("550e8400-e29b-41d4-a716-4466554400000", UuidError::TooLarge),
        ("", UuidError::Shape),
        ("x", UuidError::Shape),
        ("1-2-3-4", UuidError::Shape),
        ("1-2-3-4-5-6", UuidError::Shape),
        ("-1-1-1-1-1", UuidError::Shape),
        ("1--2-3-4", UuidError::Group),
        ("1-2-3-4-", UuidError::Group),
        ("+-2-3-4-5", UuidError::Group),
        ("550e8400-e29b-41d4-a716-44665544000g", UuidError::Group),
        ("ffffffffffffffff-1-1-1-1", UuidError::Group),
        ("٣-1-1-1-1", UuidError::Group),
    ] {
        assert_eq!(canonical_uuid(text), Err(error), "{text:?}");
    }
}

#[test]
fn literal_reads_as_a_call_of_the_core_constructor() {
    assert_eq!(
        printed("#uuid \"550E8400-e29b-41d4-a716-446655440000\""),
        "(clojure.core/__cljn-uuid-literal \"550e8400-e29b-41d4-a716-446655440000\")"
    );
    assert_eq!(
        printed("# uuid ;c\n \"1-2-3-4-5\""),
        "(clojure.core/__cljn-uuid-literal \"00000001-0002-0003-0004-000000000005\")"
    );
}

#[test]
fn literal_spans_follow_the_reader_span_contract() {
    let source = "[#uuid \"1-2-3-4-5\"]";
    let forms = read_all(0, source).unwrap();
    let Form::Vector(items) = &forms[0].node else {
        panic!("expected a vector");
    };
    let Form::List(call) = &items[0].node else {
        panic!("expected the constructor call");
    };
    assert_eq!((items[0].span.start, items[0].span.end), (1, 18));
    assert_eq!((call[0].span.start, call[0].span.end), (1, 6));
    assert_eq!((call[1].span.start, call[1].span.end), (7, 18));
}

#[test]
fn invalid_value_is_reported_over_the_value() {
    for (source, start, end) in [
        ("#uuid \"not-a-uuid\"", 6, 18),
        ("#uuid 1", 6, 7),
        ("#uuid :a", 6, 8),
        ("[#uuid ;c\n [\"x\"]]", 11, 16),
    ] {
        assert_eq!(
            first_error(source),
            ("E0044".into(), start, end),
            "{source:?}"
        );
    }
}

#[test]
fn unselected_branch_keeps_an_invalid_literal_unread() {
    let forms = read_all(0, "#?(:cljs #uuid 1 :clj 2)").unwrap();
    assert_eq!(forms[0].node.to_string(), "2");
}

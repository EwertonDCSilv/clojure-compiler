//! Unit tests for inst_literal.rs.

use super::*;
use crate::read_all;

/// Reads `source` and returns the first diagnostic's code and byte range.
fn first_error(source: &str) -> (String, u32, u32) {
    let error = read_all(0, source).unwrap_err().items.remove(0);
    let span = error.span.expect("reader diagnostics carry a span");
    (error.code.to_string(), span.start, span.end)
}

#[test]
fn every_field_may_be_omitted_from_the_right() {
    for (text, millis) in [
        ("2026", 1_767_225_600_000),
        ("2026-02", 1_769_904_000_000),
        ("2026-02-03", 1_770_076_800_000),
        ("2026-02-03T04", 1_770_091_200_000),
        ("2026-02-03T04:05", 1_770_091_500_000),
        ("2026-02-03T04:05:06", 1_770_091_506_000),
        ("2026-02-03T04:05:06.1", 1_770_091_506_100),
        ("2026-02-03T04:05:06.123456789123", 1_770_091_506_123),
    ] {
        assert_eq!(instant_millis(text), Ok(millis), "{text:?}");
    }
}

#[test]
fn offsets_and_boundaries_match_the_jvm() {
    for (text, millis) in [
        ("2026Z", 1_767_225_600_000),
        ("2026-01+01:30", 1_767_220_200_000),
        ("2026-01-01T00:00:00-23:59", 1_767_311_940_000),
        ("2026-12-31T23:59:60Z", 1_798_761_600_000),
        ("0000", -62_167_392_000_000),
        ("1582-10-10", -12_218_860_800_000),
        ("9999-12-31T23:59:59.999+00:00", 253_402_300_799_999),
        ("1969-12-31T23:59:59.999Z", -1),
    ] {
        assert_eq!(instant_millis(text), Ok(millis), "{text:?}");
    }
}

#[test]
fn malformed_text_is_a_syntax_error() {
    for text in [
        "26",
        "2026-1-01",
        "2026-01-01 00:00",
        "2026-01-01T00:00:00.Z",
        "2026-01-01T00:00:00z",
        "2026-01-01T00:00:00+0100",
        "x",
        "",
        "２０２６",
    ] {
        assert_eq!(instant_millis(text), Err(InstError::Syntax), "{text:?}");
    }
}

#[test]
fn the_first_field_out_of_range_is_reported() {
    for (text, field) in [
        ("2026-13", "months"),
        ("2026-00", "months"),
        ("2026-02-29", "days"),
        ("1500-02-29", "days"),
        ("2026-01-00", "days"),
        ("2026-01-01T24", "hours"),
        ("2026-01-01T00:60", "minutes"),
        ("2026-01-01T00:58:60", "seconds"),
        ("2026-01-01T00:00:00+24:00", "offset-hours"),
        ("2026-01-01T00:00:00+00:60", "offset-minutes"),
        ("2026-13-01T24", "months"),
    ] {
        assert_eq!(
            instant_millis(text),
            Err(InstError::Range(field)),
            "{text:?}"
        );
    }
}

#[test]
fn literal_reads_as_a_call_of_the_core_constructor() {
    let forms = read_all(0, "[#inst \"2026-01-02T03:04:05.678Z\"]").unwrap();
    assert_eq!(
        forms[0].node.to_string(),
        "[(clojure.core/__cljn-inst-literal 1767323045678)]"
    );
    let Form::Vector(items) = &forms[0].node else {
        panic!("expected a vector");
    };
    let Form::List(call) = &items[0].node else {
        panic!("expected the constructor call");
    };
    assert_eq!((items[0].span.start, items[0].span.end), (1, 33));
    assert_eq!((call[0].span.start, call[0].span.end), (1, 6));
    assert_eq!((call[1].span.start, call[1].span.end), (7, 33));
}

#[test]
fn invalid_value_is_reported_over_the_value() {
    for (source, start, end) in [
        ("#inst \"2026-13\"", 6, 15),
        ("#inst 1", 6, 7),
        ("#inst ;c\n [1]", 10, 13),
    ] {
        assert_eq!(
            first_error(source),
            ("E0045".into(), start, end),
            "{source:?}"
        );
    }
    let message = read_all(0, "#inst \"2026-13\"")
        .unwrap_err()
        .items
        .remove(0);
    assert!(message.message.contains("`2026-13`"), "{}", message.message);
}

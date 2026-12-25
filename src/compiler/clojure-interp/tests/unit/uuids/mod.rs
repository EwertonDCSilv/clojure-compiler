//! Unit tests for uuids.rs: the runtime's `__cljn-uuid-parse` and
//! `__cljn-random-uuid` primitives (#1281).

use super::*;

fn parsed(text: &str) -> String {
    clojure_value::pr_str(&parse(text))
}

#[test]
fn parse_canonicalizes_lenient_jdk_texts() {
    assert_eq!(
        parsed("550E8400-E29B-41D4-A716-446655440000"),
        "\"550e8400-e29b-41d4-a716-446655440000\""
    );
    assert_eq!(
        parsed("1-2-3-4-5"),
        "\"00000001-0002-0003-0004-000000000005\""
    );
    assert_eq!(
        parsed("+a-b-c-d-123456789abcdef"),
        "\"0000000a-000b-000c-000d-456789abcdef\""
    );
}

#[test]
fn parse_failures_give_the_jvm_class_and_message() {
    assert_eq!(parsed("nope"), "[0 \"Invalid UUID string: nope\"]");
    assert_eq!(
        parsed("550e8400-e29b-41d4-a716-446655440000-1"),
        "[0 \"UUID string too large\"]"
    );
    assert_eq!(
        parsed("1-2-3-4-5-6"),
        "[0 \"Invalid UUID string: 1-2-3-4-5-6\"]"
    );
    assert_eq!(parsed("1-2-3-4-"), "[1 \"\"]");
    assert_eq!(
        parsed("550e8400-e29b-41d4-a716-44665544000z"),
        "[1 \"Error at index 11 in: \\\"44665544000z\\\"\"]"
    );
    assert_eq!(parse_group("+"), Err(GroupError::At(1)));
    assert_eq!(parse_group(" 1"), Err(GroupError::At(0)));
    assert_eq!(parse_group("7fffffffffffffff"), Ok(i64::MAX as u64));
    assert_eq!(parse_group("8000000000000000"), Err(GroupError::At(15)));
}

#[test]
fn random_uuids_are_version_4_of_the_ietf_variant() {
    assert_eq!(v4_text([0xff; 16]), "ffffffff-ffff-4fff-bfff-ffffffffffff");
    let text = random_text().expect("bytes aleatórios");
    assert_eq!(text.len(), 36);
    assert_eq!(text.as_bytes()[14], b'4');
    assert!(
        matches!(text.as_bytes()[19], b'8' | b'9' | b'a' | b'b'),
        "{text}"
    );
    assert_ne!(text, random_text().unwrap());
}

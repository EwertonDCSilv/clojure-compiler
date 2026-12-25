//! Unit tests for text.rs.

use super::*;

#[test]
fn ascii_text_counts_and_indexes_its_bytes() {
    let text = Text::from("abc");
    assert!(text.is_ascii());
    assert_eq!(text.unit_count(), 3);
    assert_eq!(text.unit_at(2), Some('c'));
    assert_eq!(text.unit_at(3), None);
}

#[test]
fn bmp_and_supplementary_text_counts_utf16_units() {
    let text = Text::from("λ😀b");
    assert!(!text.is_ascii());
    assert_eq!(text.unit_count(), 4);
    assert_eq!(text.unit_at(0), Some('λ'));
    assert_eq!(text.unit_at(1).map(utf16::char_code), Some(0xD83D));
    assert_eq!(text.unit_at(2).map(utf16::char_code), Some(0xDE00));
    assert_eq!(text.unit_at(3), Some('b'));
    assert_eq!(text.unit_at(4), None);
}

#[test]
fn push_str_keeps_the_facts_of_the_grown_text() {
    let mut text = Text::from("ab");
    text.push_str("c");
    assert!(text.is_ascii());
    text.push_str("é");
    assert_eq!(
        (text.as_str(), text.is_ascii(), text.unit_count()),
        ("abcé", false, 4)
    );
}

#[test]
fn push_str_joins_surrogate_halves_that_meet() {
    let mut text = Text::from(utf16::unit_char(0xD83D).to_string());
    text.push_str(&utf16::unit_char(0xDE00).to_string());
    assert_eq!(text.as_str(), "😀");
    assert_eq!(text.unit_count(), 2);
}

#[test]
fn push_str_leaves_a_shared_copy_unchanged() {
    let mut text = Text::from("a");
    let shared = text.clone();
    text.push_str("b");
    assert_eq!((shared.as_str(), text.as_str()), ("a", "ab"));
    assert!(!Text::ptr_eq(&shared, &text));
    assert_eq!((shared.unit_count(), text.unit_count()), (1, 2));
}

#[test]
fn text_compares_and_hashes_as_its_str() {
    use std::collections::HashSet;
    assert_eq!(Text::from("x"), Text::from(String::from("x")));
    let (a, b) = (Text::from("a"), Text::from("b"));
    assert!(a < b);
    let set: HashSet<Text> = [Text::from("k")].into_iter().collect();
    assert!(set.contains("k"));
}

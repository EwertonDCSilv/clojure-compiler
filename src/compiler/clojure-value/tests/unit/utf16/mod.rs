//! Unit tests for utf16.rs: text as UTF-16 units, lone surrogates escaped.

use super::*;

const SMILE: &str = "a\u{1F600}b";

#[test]
fn ascii_bmp_and_supplementary_text_count_utf16_units() {
    assert_eq!(unit_count("abc"), 3);
    assert_eq!(unit_count("λé"), 2);
    assert_eq!(unit_count(SMILE), 4);
    assert_eq!(units(SMILE), vec![97, 0xD83D, 0xDE00, 98]);
    assert_eq!(unit_count(""), 0);
}

#[test]
fn a_unit_of_a_pair_is_an_escaped_half() {
    let chars = unit_chars(SMILE);
    assert_eq!(chars.len(), 4);
    assert_eq!(char_code(chars[1]), 0xD83D);
    assert_eq!(char_code(chars[2]), 0xDE00);
    assert_eq!(unit_at(SMILE, 3), Some('b'));
    assert_eq!(unit_at(SMILE, 4), None);
    assert_eq!(unit_at("abc", 1), Some('b'));
    assert_eq!(char_code('é'), 0xE9);
}

#[test]
fn halves_join_back_into_their_scalar() {
    let halves: String = unit_chars("\u{1F600}").into_iter().collect();
    assert_ne!(halves, "\u{1F600}");
    assert_eq!(joined(&halves), "\u{1F600}");
    assert_eq!(from_units(&[0xD83D, 0xDE00]), "\u{1F600}");
    assert!(matches!(joined("plain"), Cow::Borrowed("plain")));
}

#[test]
fn a_lone_half_stays_one_unit_and_prints_as_a_question_mark() {
    let lone = from_units(&[97, 0xD83D]);
    assert_eq!(unit_count(&lone), 2);
    assert_eq!(units(&lone), vec![97, 0xD83D]);
    assert_eq!(printable(&lone), "a?");
    assert_eq!(printable(SMILE), SMILE);
    assert_eq!(escaped_unit('a'), None);
}

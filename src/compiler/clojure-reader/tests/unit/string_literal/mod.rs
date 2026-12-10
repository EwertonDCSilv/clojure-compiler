//! Unit tests for string_literal.rs.

use super::*;

fn span(start: u32, end: u32) -> Span {
    Span::new(0, start, end)
}

#[test]
fn surrogate_pairs_combine_into_one_scalar() {
    let mut text = StringText::default();
    text.push(Unit::Surrogate(0xd83d, span(1, 7)))
        .expect("alto");
    text.push(Unit::Surrogate(0xde00, span(7, 13)))
        .expect("baixo");
    assert_eq!(text.finish(), Ok("\u{1f600}".into()));
}

#[test]
fn isolated_surrogates_report_the_first_unpaired_escape() {
    let mut high_then_char = StringText::default();
    high_then_char
        .push(Unit::Surrogate(0xd800, span(1, 7)))
        .expect("alto");
    assert_eq!(high_then_char.push(Unit::Scalar('x')), Err(span(1, 7)));

    let mut low_alone = StringText::default();
    assert_eq!(
        low_alone.push(Unit::Surrogate(0xdc00, span(2, 8))),
        Err(span(2, 8))
    );

    let mut two_highs = StringText::default();
    two_highs
        .push(Unit::Surrogate(0xdbff, span(1, 7)))
        .expect("alto");
    assert_eq!(
        two_highs.push(Unit::Surrogate(0xd800, span(7, 13))),
        Err(span(1, 7))
    );

    let mut unfinished = StringText::default();
    unfinished
        .push(Unit::Surrogate(0xd83d, span(3, 9)))
        .expect("alto");
    assert_eq!(unfinished.finish(), Err(span(3, 9)));
}

#[test]
fn escape_digits_stop_at_separators_and_macro_characters() {
    for c in [' ', ',', '"', '(', '#', '%', '\\', '\u{3000}'] {
        assert!(ends_escape_digits(c), "{c:?}");
    }
    for c in ['a', '8', '.', '/', '\u{a0}'] {
        assert!(!ends_escape_digits(c), "{c:?}");
    }
}

#[test]
fn escape_digits_accumulate_up_to_the_limit() {
    let mut reader = Reader::new(0, "234 ");
    assert_eq!(reader.read_escape_digits('1', OCTAL), Ok(0o123));
    assert_eq!(reader.peek(), Some('4'));

    let mut stops = Reader::new(0, "7,");
    assert_eq!(stops.read_escape_digits('0', OCTAL), Ok(0o7));
    assert_eq!(stops.peek(), Some(','));

    let mut invalid = Reader::new(0, "9");
    assert_eq!(invalid.read_escape_digits('1', OCTAL), Err('9'));
    assert_eq!(
        Reader::new(0, "").read_escape_digits('g', UNICODE),
        Err('g')
    );
}

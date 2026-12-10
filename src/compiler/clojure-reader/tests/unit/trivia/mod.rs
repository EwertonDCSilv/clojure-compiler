//! Unit tests for trivia.rs.

use super::*;

/// Every code point `Character.isWhitespace` accepts on JDK 21.0.9.
const JAVA_WHITESPACE: [u32; 25] = [
    0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x1680, 0x2000, 0x2001, 0x2002,
    0x2003, 0x2004, 0x2005, 0x2006, 0x2008, 0x2009, 0x200a, 0x2028, 0x2029, 0x205f, 0x3000,
];

#[test]
fn whitespace_matches_the_java_domain_exactly() {
    let accepted: Vec<u32> = (0..=0x10ffff_u32)
        .filter_map(char::from_u32)
        .filter(|&c| is_whitespace(c))
        .map(u32::from)
        .collect();
    assert_eq!(accepted, JAVA_WHITESPACE);
}

#[test]
fn non_breaking_spaces_nel_and_bom_are_not_whitespace() {
    for c in [
        '\u{85}', '\u{a0}', '\u{2007}', '\u{202f}', '\u{feff}', '\u{180e}',
    ] {
        assert!(!is_whitespace(c), "{c:?}");
        assert!(!is_separator(c), "{c:?}");
    }
}

#[test]
fn the_comma_separates_but_is_not_whitespace() {
    assert!(is_separator(','));
    assert!(!is_whitespace(','));
    assert!(is_separator('\u{3000}'));
}

#[test]
fn line_comments_end_after_cr_or_lf() {
    assert!(ends_line_comment('\n'));
    assert!(ends_line_comment('\r'));
    assert!(!ends_line_comment('\u{2028}'));
    assert!(!ends_line_comment('\u{85}'));
}

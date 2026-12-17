//! Unit tests for decimal_literal.rs.

use super::*;

#[test]
fn float_literals_follow_the_lisp_reader_float_pattern() {
    for token in [
        "1.0", "1.", "1e1", "1.e1", "1E+1", "-1e-1", "+0.0", "01.5", "0e0",
    ] {
        assert!(is_float_literal(token), "{token:?}");
    }
    for token in [
        "", "+", ".5", "1.5e", "1e+", "1.2.3", "1..2", "1e1.5", "1ee1", "inf", "1_0.0", "1.5x",
    ] {
        assert!(!is_float_literal(token), "{token:?}");
    }
}

#[test]
fn decimal_integers_allow_one_sign_and_digits_only() {
    assert!(is_decimal_integer("12"));
    assert!(is_decimal_integer("-0"));
    assert!(is_decimal_integer("+7"));
    assert!(!is_decimal_integer("+"));
    assert!(!is_decimal_integer("1.0"));
    assert!(!is_decimal_integer("--1"));
}

#[test]
fn bigdecimal_text_drops_the_suffix_and_a_plus_sign() {
    for (token, text) in [
        ("1.5M", Some("1.5")),
        ("+1e1M", Some("1e1")),
        ("-0.0M", Some("-0.0")),
        ("7M", Some("7")),
        ("1.M", Some("1.")),
        ("1.5N", None),
        ("1e1.5M", None),
        ("1.5MM", None),
        ("M", None),
        ("1.5", None),
    ] {
        assert_eq!(bigdecimal_text(token), text, "{token}");
    }
}

#[test]
fn other_suffixed_tokens_report_e0022_over_the_token() {
    let reader = Reader::new(1, "");
    let span = Span::new(1, 0, 4);
    let code = |token| {
        reader
            .arbitrary_precision_suffix(token, span)
            .map(|diagnostic| diagnostic.code)
    };
    assert_eq!(code("12N"), Some("E0022"));
    assert_eq!(code("1.5N"), Some("E0022"));
    assert_eq!(code("1E1N"), Some("E0022"));
    assert_eq!(code("N"), Some("E0022"));
    assert_eq!(code("1.0.0M"), Some("E0022"));
    assert_eq!(code("12"), None);
}

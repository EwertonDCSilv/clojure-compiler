//! Unit tests for decimal_text.rs.

use super::*;

#[test]
fn decimal_text_reads_signed_points_and_exponents() {
    assert_eq!(decimal_text_double("1.5"), Some(1.5));
    assert_eq!(decimal_text_double("+.5"), Some(0.5));
    assert_eq!(decimal_text_double("2."), Some(2.0));
    assert_eq!(decimal_text_double("-1e3"), Some(-1000.0));
    assert_eq!(decimal_text_double("1E-2"), Some(0.01));
    let zero = decimal_text_double("-0").expect("a negative zero");
    assert!(zero == 0.0 && zero.is_sign_negative());
}

#[test]
fn decimal_text_rejects_what_big_decimal_rejects() {
    for text in [
        "", "x", ".", "+", "1.2.3", "1e", "1e+", "e5", "inf", "Infinity", "NaN", "0x10", "1_0",
        " 1",
    ] {
        assert_eq!(decimal_text_double(text), None, "{text:?}");
    }
}

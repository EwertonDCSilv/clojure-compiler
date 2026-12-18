//! Unit tests for integer_literal.rs.

use super::*;

/// The `i64` result of `tok`.
fn long(value: i64) -> Option<Result<IntegerValue, RadixError>> {
    Some(Ok(IntegerValue::Long(value)))
}

/// The BigInt result of `tok`, by its canonical decimal text.
fn big(text: &str) -> Option<Result<IntegerValue, RadixError>> {
    Some(Ok(IntegerValue::Big(text.to_string())))
}

#[test]
fn reads_hexadecimal_octal_and_explicit_radix_values() {
    let cases = [
        ("0x2a", 42),
        ("0X2A", 42),
        ("0x1e3", 483),
        ("-0x2a", -42),
        ("+0x2a", 42),
        ("052", 42),
        ("-052", -42),
        ("+052", 42),
        ("00", 0),
        ("-00", 0),
        ("2r101010", 42),
        ("2R101010", 42),
        ("-2r101010", -42),
        ("36r16", 42),
        ("36rZZ", 1295),
        ("36rzz", 1295),
        ("8r777", 511),
        ("10r99", 99),
    ];
    for (tok, value) in cases {
        assert_eq!(parse_radix_integer(tok), long(value), "{tok}");
    }
}

#[test]
fn n_is_a_digit_in_an_explicit_radix_and_a_suffix_otherwise() {
    assert_eq!(parse_radix_integer("36rZN"), long(1283));
    assert_eq!(parse_radix_integer("36r1N"), long(59));
    assert_eq!(parse_radix_integer("36rM"), long(22));
    for (tok, error) in [
        ("2r101N", RadixError::InvalidDigit('N', 2)),
        ("16rFFN", RadixError::InvalidDigit('N', 16)),
    ] {
        assert_eq!(parse_radix_integer(tok), Some(Err(error)), "{tok}");
    }
    for (tok, text) in [
        ("0x2aN", "42"),
        ("052N", "42"),
        ("-0xFFN", "-255"),
        ("-0x0N", "0"),
        ("00N", "0"),
    ] {
        assert_eq!(parse_radix_integer(tok), big(text), "{tok}");
    }
}

#[test]
fn values_reach_both_i64_limits() {
    let max = format!("2r{}", "1".repeat(63));
    let min = format!("-2r1{}", "0".repeat(63));
    let cases = [
        ("0x7fffffffffffffff", i64::MAX),
        ("-0x8000000000000000", i64::MIN),
        ("0777777777777777777777", i64::MAX),
        ("-01000000000000000000000", i64::MIN),
        (max.as_str(), i64::MAX),
        (min.as_str(), i64::MIN),
    ];
    for (tok, value) in cases {
        assert_eq!(parse_radix_integer(tok), long(value), "{tok}");
    }
}

#[test]
fn values_beyond_i64_are_bigints_with_exact_decimal_text() {
    let past_max = format!("2r1{}", "0".repeat(63));
    for (tok, text) in [
        ("0x8000000000000000", "9223372036854775808"),
        ("-0x8000000000000001", "-9223372036854775809"),
        ("0xffffffffffffffff", "18446744073709551615"),
        ("0x10000000000000000", "18446744073709551616"),
        ("01000000000000000000000", "9223372036854775808"),
        ("36rZZZZZZZZZZZZZ", "170581728179578208255"),
        (past_max.as_str(), "9223372036854775808"),
    ] {
        assert_eq!(parse_radix_integer(tok), big(text), "{tok}");
    }
}

#[test]
fn decimal_integers_follow_the_clojure_grammar() {
    let long = |value| Some(IntegerValue::Long(value));
    let big = |text: &str| Some(IntegerValue::Big(text.to_string()));
    assert_eq!(decimal_integer("0"), long(0));
    assert_eq!(decimal_integer("-42"), long(-42));
    assert_eq!(decimal_integer("+9223372036854775807"), long(i64::MAX));
    assert_eq!(decimal_integer("-9223372036854775808"), long(i64::MIN));
    assert_eq!(
        decimal_integer("9223372036854775808"),
        big("9223372036854775808")
    );
    assert_eq!(
        decimal_integer("-9223372036854775809"),
        big("-9223372036854775809")
    );
    assert_eq!(decimal_integer("42N"), big("42"));
    assert_eq!(decimal_integer("-0N"), big("0"));
    assert_eq!(decimal_integer("+7N"), big("7"));
    for tok in ["", "-", "N", "01", "1.0", "1e3", "42NN", "4x", "--1", "0x1"] {
        assert_eq!(decimal_integer(tok), None, "{tok}");
    }
}

#[test]
fn decimal_text_converts_any_radix_exactly() {
    assert_eq!(decimal_text(&[], 16, Sign::Negative), "0");
    assert_eq!(decimal_text(&[0, 0], 10, Sign::Negative), "0");
    assert_eq!(decimal_text(&[15, 15], 16, Sign::Positive), "255");
    assert_eq!(decimal_text(&[1, 0, 1], 2, Sign::Negative), "-5");
    let ones = vec![1; 128];
    assert_eq!(
        decimal_text(&ones, 2, Sign::Positive),
        "340282366920938463463374607431768211455"
    );
}

#[test]
fn an_invalid_digit_is_reported_before_an_overflow() {
    let long = format!("2r{}2", "1".repeat(70));
    assert_eq!(
        parse_radix_integer(&long),
        Some(Err(RadixError::InvalidDigit('2', 2)))
    );
}

#[test]
fn malformed_radix_literals_are_rejected() {
    for (tok, error) in [
        ("08", RadixError::LeadingZero),
        ("09", RadixError::LeadingZero),
        ("0778", RadixError::LeadingZero),
        ("-08N", RadixError::LeadingZero),
        ("1r0", RadixError::RadixOutOfRange(1)),
        ("37r1", RadixError::RadixOutOfRange(37)),
        ("99r1", RadixError::RadixOutOfRange(99)),
        ("2r102", RadixError::InvalidDigit('2', 2)),
        ("8r8", RadixError::InvalidDigit('8', 8)),
    ] {
        assert_eq!(parse_radix_integer(tok), Some(Err(error)), "{tok}");
    }
}

#[test]
fn other_tokens_are_left_to_the_decimal_path() {
    for tok in [
        "0", "-0", "+0", "0N", "42", "-7", "42N", "0.5", "1e3", "0e1", "1.5M", "0x", "0xg", "0x-1",
        "0x2a.5", "0x2aM", "2r", "1r", "100r1", "02r1", "0r0", "2r1.0", "36r-1", "12oops", "1foo",
    ] {
        assert_eq!(parse_radix_integer(tok), None, "{tok}");
    }
}

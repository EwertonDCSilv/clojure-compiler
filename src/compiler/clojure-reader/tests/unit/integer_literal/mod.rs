//! Unit tests for integer_literal.rs.

use super::*;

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
        assert_eq!(parse_radix_integer(tok), Some(Ok(value)), "{tok}");
    }
}

#[test]
fn n_is_a_digit_in_an_explicit_radix_and_a_suffix_otherwise() {
    assert_eq!(parse_radix_integer("36rZN"), Some(Ok(1283)));
    assert_eq!(parse_radix_integer("36r1N"), Some(Ok(59)));
    assert_eq!(parse_radix_integer("36rM"), Some(Ok(22)));
    for (tok, error) in [
        ("2r101N", RadixError::InvalidDigit('N', 2)),
        ("16rFFN", RadixError::InvalidDigit('N', 16)),
        ("0x2aN", RadixError::BigIntSuffix),
        ("052N", RadixError::BigIntSuffix),
        ("-0xFFN", RadixError::BigIntSuffix),
    ] {
        assert_eq!(parse_radix_integer(tok), Some(Err(error)), "{tok}");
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
        assert_eq!(parse_radix_integer(tok), Some(Ok(value)), "{tok}");
    }
}

#[test]
fn values_beyond_i64_are_out_of_range() {
    let past_max = format!("2r1{}", "0".repeat(63));
    for tok in [
        "0x8000000000000000",
        "-0x8000000000000001",
        "0xffffffffffffffff",
        "0x10000000000000000",
        "01000000000000000000000",
        "36rZZZZZZZZZZZZZ",
        past_max.as_str(),
    ] {
        assert_eq!(
            parse_radix_integer(tok),
            Some(Err(RadixError::OutOfRange)),
            "{tok}"
        );
    }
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

//! Unit tests for the build-time host natives.

use super::*;

#[test]
fn parse_int_reads_signed_digits_in_a_radix() {
    assert_eq!(parse_int("21", 10), Ok(21));
    assert_eq!(parse_int("+7", 10), Ok(7));
    assert_eq!(parse_int("-ff", 16), Ok(-255));
    assert_eq!(parse_int("z", 36), Ok(35));
    assert_eq!(parse_int("-2147483648", 10), Ok(-2_147_483_648));
}

#[test]
fn parse_int_rejects_what_java_rejects() {
    let message = |text: &str| format!("For input string: \"{text}\"");
    assert_eq!(parse_int("2147483648", 10), Err(message("2147483648")));
    assert_eq!(parse_int("12a", 10), Err(message("12a")));
    assert_eq!(parse_int("", 10), Err(message("")));
    assert_eq!(parse_int("-", 10), Err(message("-")));
    assert_eq!(parse_int(" 1", 10), Err(message(" 1")));
    assert!(parse_int("1", 37).unwrap_err().contains("radix"));
    assert!(parse_int("1", 1).unwrap_err().contains("radix"));
}

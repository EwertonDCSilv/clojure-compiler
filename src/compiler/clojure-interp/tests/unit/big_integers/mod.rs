//! Unit tests for big_integers.rs: the runtime's `__cljn-bigint-parse` and
//! `__cljn-integer-to-string` primitives (#1359).

use super::*;

fn parsed(text: &str, radix: i64, java: bool) -> String {
    clojure_value::pr_str(&parse(text, radix, java).expect("a radix in range"))
}

#[test]
fn parse_reads_a_signed_integer_as_a_bigint_or_a_big_integer() {
    assert_eq!(parsed("42", 10, false), "42N");
    assert_eq!(parsed("-ff", 16, false), "-255N");
    assert_eq!(
        parsed("+1180591620717411303424", 10, true),
        "1180591620717411303424"
    );
    let boxed = parse("7", 10, true).expect("a radix in range");
    assert!(matches!(&boxed, Value::Host(object) if object.class == "java.math.BigInteger"));
}

#[test]
fn parse_gives_nil_for_malformed_text_and_fails_outside_its_limits() {
    for text in ["", "-", "12x", "1.5", " 1"] {
        assert_eq!(parsed(text, 10, false), "nil", "{text:?}");
    }
    assert_eq!(parsed("2", 2, false), "nil");
    assert!(parse("1", 1, false).is_err());
    assert!(parse("1", 37, false).is_err());
    assert!(parse(&"9".repeat(40), 10, false).is_err());
}

#[test]
fn integer_text_writes_lowercase_digits_without_a_suffix() {
    assert_eq!(integer_text(&Value::Int(255), 16), Ok("ff".to_string()));
    assert_eq!(integer_text(&Value::Int(-5), 2), Ok("-101".to_string()));
    assert_eq!(integer_text(&Value::Int(0), 36), Ok("0".to_string()));
    assert_eq!(
        integer_text(&Value::BigInt(1 << 70), 99),
        Ok("1180591620717411303424".to_string())
    );
    assert_eq!(integer_text(&big_integer(-35), 36), Ok("-z".to_string()));
    assert_eq!(
        integer_text(&Value::BigInt(i128::MIN), 10),
        Ok(i128::MIN.to_string())
    );
    assert!(integer_text(&Value::Float(1.0), 10).is_err());
}

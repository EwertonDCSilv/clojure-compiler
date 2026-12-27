//! Unit tests for primitives/format.rs.

use super::*;

/// `(apply format pattern args)` or its error.
fn run(pattern: &str, args: &[Value]) -> Result<String, String> {
    format(pattern, args)
}

#[test]
fn strings_and_integers_follow_java_formatter() {
    let args = [Value::str("a"), Value::Int(3)];
    assert_eq!(run("%s-%d", &args).unwrap(), "a-3");
    assert_eq!(
        run("%S|%.2s", &[Value::str("ab"), Value::str("xyz")]).unwrap(),
        "AB|xy"
    );
    assert_eq!(
        run("%s %s", &[Value::Nil, Value::Bool(true)]).unwrap(),
        "null true"
    );
    assert_eq!(
        run("%d", &[Value::BigInt(1 << 70)]).unwrap(),
        (1i128 << 70).to_string()
    );
}

#[test]
fn width_flags_and_signs_pad_like_the_jvm() {
    let n = [Value::Int(42)];
    assert_eq!(
        run("%5d|%-5d|%05d", &[n[0].clone(), n[0].clone(), n[0].clone()]).unwrap(),
        "   42|42   |00042"
    );
    assert_eq!(
        run("%+d % d", &[Value::Int(5), Value::Int(5)]).unwrap(),
        "+5  5"
    );
    assert_eq!(run("%05d", &[Value::Int(-42)]).unwrap(), "-0042");
    assert_eq!(
        run("%3s|%-3s|", &[Value::str("a"), Value::str("b")]).unwrap(),
        "  a|b  |"
    );
}

#[test]
fn floats_use_six_decimals_and_two_exponent_digits() {
    assert_eq!(run("%.2f", &[Value::Float(1.23456)]).unwrap(), "1.23");
    assert_eq!(run("%f", &[Value::Float(1.5)]).unwrap(), "1.500000");
    assert_eq!(run("%e", &[Value::Float(1234.5)]).unwrap(), "1.234500e+03");
    assert_eq!(run("%.1E", &[Value::Float(0.00012)]).unwrap(), "1.2E-04");
    assert_eq!(run("%08.3f", &[Value::Float(-3.5)]).unwrap(), "-003.500");
}

#[test]
fn radix_char_boolean_and_literal_conversions() {
    let args = [
        Value::Int(255),
        Value::Int(255),
        Value::Int(8),
        Value::Char('z'),
        Value::Bool(true),
    ];
    assert_eq!(
        run("%x %X %o %c %b %%", &args).unwrap(),
        "ff FF 10 z true %"
    );
    assert_eq!(run("%x", &[Value::Int(-1)]).unwrap(), "ffffffffffffffff");
    assert_eq!(run("%c%n", &[Value::Int(65)]).unwrap(), "A\n");
    assert_eq!(
        run("%b %B", &[Value::Nil, Value::Int(0)]).unwrap(),
        "false TRUE"
    );
}

#[test]
fn missing_arguments_and_wrong_types_fail() {
    assert_eq!(
        run("%s %s", &[Value::Int(1)]).unwrap_err(),
        "format: falta argumento para %s"
    );
    assert_eq!(
        run("%d", &[Value::Float(1.0)]).unwrap_err(),
        "format: %d não aceita float"
    );
    assert!(run("%f", &[Value::Int(1)]).is_err());
    assert!(run("%.2d", &[Value::Int(1)]).is_err());
    assert!(run("%q", &[Value::Int(1)])
        .unwrap_err()
        .contains("não suportada"));
    assert!(run("abc %", &[]).unwrap_err().contains("incompleta"));
    assert!(run("%c", &[Value::Int(-1)]).is_err());
}

#[test]
fn text_without_directives_is_unchanged() {
    assert_eq!(run("plain", &[]).unwrap(), "plain");
}

#[test]
fn a_negative_byte_prints_its_eight_bits_in_hex_and_octal() {
    let byte = super::super::numbers::boxed_byte(-61);
    assert_eq!(
        run(
            "%02X %x %o %d",
            &[byte.clone(), byte.clone(), byte.clone(), byte]
        ),
        Ok("C3 c3 303 -61".to_string())
    );
    assert_eq!(
        run("%X", &[Value::Int(-61)]),
        Ok("FFFFFFFFFFFFFFC3".to_string())
    );
}

#[test]
fn groups_decimal_digits_after_a_negative_sign() {
    assert_eq!(
        run(
            "%,d|%,d|%,d",
            &[Value::Int(12), Value::Int(-1234), Value::Int(1000000)]
        )
        .unwrap(),
        "12|-1,234|1,000,000"
    );
}

#[test]
fn floating_conversions_round_decimal_ties_and_handle_nonfinite_values() {
    let values = [
        Value::Float(2.675),
        Value::Float(-1.005),
        Value::Float(9.96),
        Value::Float(-0.04),
        Value::Float(f64::NAN),
        Value::Float(f64::INFINITY),
        Value::Float(f64::NEG_INFINITY),
    ];
    assert_eq!(
        run("%.2f %.2f %.1e %.1f %f %f %e", &values).unwrap(),
        "2.68 -1.01 1.0e+01 -0.0 NaN Infinity -Infinity"
    );
}

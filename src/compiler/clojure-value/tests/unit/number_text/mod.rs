//! Unit tests for number_text.rs.

use super::*;

fn printed(x: f64) -> String {
    let mut out = String::new();
    write_double(&mut out, x);
    out
}

#[test]
fn doubles_print_with_the_jdk_digits_and_layout() {
    assert_eq!(printed(1234567.0), "1234567.0");
    assert_eq!(printed(1e7), "1.0E7");
    assert_eq!(printed(1e-4), "1.0E-4");
    assert_eq!(printed(4.9e-324), "4.9E-324");
    assert_eq!(printed(1.0 / 3.0), "0.3333333333333333");
    assert_eq!(printed(-0.0), "-0.0");
}

#[test]
fn non_finite_doubles_print_as_reader_symbols_and_str_as_words() {
    assert_eq!(printed(f64::NAN), "##NaN");
    assert_eq!(printed(f64::INFINITY), "##Inf");
    assert_eq!(printed(f64::NEG_INFINITY), "##-Inf");
    assert_eq!(double_str_text(f64::NAN), "NaN");
    assert_eq!(double_str_text(f64::INFINITY), "Infinity");
    assert_eq!(double_str_text(f64::NEG_INFINITY), "-Infinity");
    assert_eq!(double_str_text(1e10), "1.0E10");
}

//! Unit tests for double_text.rs.

use super::*;

fn decimal(digits: &str, exponent: i32) -> Decimal {
    Decimal {
        digits: digits.into(),
        exponent,
    }
}

#[test]
fn shortest_decimal_pads_one_digit_results_to_the_closest_two_digits() {
    assert_eq!(shortest_decimal(4.9e-324), decimal("49", -324));
    assert_eq!(shortest_decimal(1.0e10), decimal("1", 10));
    assert_eq!(shortest_decimal(0.0), decimal("0", 0));
    assert_eq!(shortest_decimal(123.25), decimal("12325", 2));
}

#[test]
fn plain_text_places_the_point_and_keeps_one_fraction_digit() {
    assert_eq!(plain_text(&decimal("1", -3)), "0.001");
    assert_eq!(plain_text(&decimal("15", -1)), "0.15");
    assert_eq!(plain_text(&decimal("1", 2)), "100.0");
    assert_eq!(plain_text(&decimal("12325", 2)), "123.25");
    assert_eq!(plain_text(&decimal("0", 0)), "0.0");
}

#[test]
fn scientific_text_uses_an_upper_case_exponent_and_one_fraction_digit() {
    assert_eq!(scientific_text(&decimal("1", 10)), "1.0E10");
    assert_eq!(scientific_text(&decimal("49", -324)), "4.9E-324");
    assert_eq!(
        scientific_text(&decimal("9007199254740992", 15)),
        "9.007199254740992E15"
    );
}

#[test]
fn java_double_text_switches_notation_at_1e_minus_3_and_1e7() {
    assert_eq!(java_double_text(0.000_999), "9.99E-4");
    assert_eq!(java_double_text(0.001), "0.001");
    assert_eq!(java_double_text(9_999_999.5), "9999999.5");
    assert_eq!(java_double_text(1.0e7), "1.0E7");
    assert_eq!(java_double_text(-0.0), "-0.0");
    assert_eq!(java_double_text(-2.5e-7), "-2.5E-7");
}

#[test]
fn an_exact_tie_between_shortest_decimals_picks_the_even_digit() {
    // 77756001592840.125 lies halfway between ...40.12 and ...40.13; the sums
    // are exact and keep the literals within clippy's precision lint.
    assert_eq!(
        java_double_text(77_756_001_592_840.0 + 0.125),
        "7.775600159284012E13"
    );
    assert_eq!(
        java_double_text(888_499_745_555_721.0 + 0.25),
        "8.884997455557212E14"
    );
}

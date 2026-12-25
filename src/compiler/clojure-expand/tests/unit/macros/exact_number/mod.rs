//! Unit tests for exact_number.rs: each expected hash and printed form is
//! what the pinned Clojure 1.12.5 JVM printed for the same literal.

use super::*;

fn exact(source: &str) -> Option<Exact> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    Exact::of(&form.node)
}

fn hash(source: &str) -> i32 {
    exact(source).expect("exact literal").hash_code()
}

fn printed(source: &str) -> String {
    let value = exact(source).expect("exact literal");
    value.form(Span::point(0, 0)).node.to_string()
}

#[test]
fn ratios_hash_their_reduced_terms() {
    assert_eq!(hash("1/2"), 3);
    assert_eq!(hash("-7/3"), -6);
    assert_eq!(hash("2/4"), 3);
    assert_eq!(hash("123456789012345678901234567890/7"), 273_642_573);
}

#[test]
fn bigints_hash_as_longs_until_they_overflow_one() {
    assert_eq!(hash("1N"), 1);
    assert_eq!(hash("12345678901234567890N"), -1_436_577_082);
    assert_eq!(hash("-12345678901234567890N"), 1_436_577_082);
    assert_eq!(
        hash("170141183460469231731687303715884105727N"),
        2_147_452_864
    );
}

#[test]
fn bigdecimals_hash_their_unscaled_value_and_scale() {
    assert_eq!(hash("1.5M"), 466);
    assert_eq!(hash("2.50M"), 7752);
    assert_eq!(hash("1e3M"), 28);
    assert_eq!(hash("0.0M"), 1);
    assert_eq!(hash("1.00M"), 3102);
    assert_eq!(hash("-1.5M"), -464);
    assert_eq!(hash("99999999999999999999999.123M"), 16_061_712);
}

#[test]
fn ratios_print_reduced_or_as_the_integer_they_reduce_to() {
    assert_eq!(printed("2/4"), "1/2");
    assert_eq!(printed("-6/4"), "-3/2");
    assert_eq!(printed("4/2"), "2");
    assert_eq!(printed("20000000000000000000/10000000000000000000"), "2N");
    assert_eq!(
        printed("123456789012345678901234567890/7"),
        "17636684144620811271604938270N"
    );
}

#[test]
fn bigdecimals_print_as_big_decimal_to_string() {
    assert_eq!(printed("1e3M"), "1E+3M");
    assert_eq!(printed("1.5e-7M"), "1.5E-7M");
    assert_eq!(printed("0.000001M"), "0.000001M");
    assert_eq!(printed("123.456e5M"), "1.23456E+7M");
    assert_eq!(printed("-2.5E-3M"), "-0.0025M");
    assert_eq!(printed("0E+3M"), "0E+3M");
    assert_eq!(printed("100M"), "100M");
    assert_eq!(printed("1e0M"), "1M");
}

#[test]
fn equal_values_share_an_equality_key() {
    let key = |source| exact(source).expect("exact literal").equality_key();
    assert_eq!(key("1.0M"), key("1.00M"));
    assert_eq!(key("0.0M"), key("0E+3M"));
    assert_ne!(key("1.5M"), key("15M"));
    assert_eq!(key("2/4"), key("1/2"));
    assert_eq!(key("4/2"), key("2N"));
}

#[test]
fn a_zero_denominator_has_no_value() {
    assert_eq!(ratio("1", "0"), None);
}

#[test]
fn other_forms_and_out_of_range_literals_have_no_value() {
    assert_eq!(exact("(foo \"1\")"), None);
    assert_eq!(exact("1"), None);
    assert_eq!(exact("1701411834604692317316873037158841057270N"), None);
}

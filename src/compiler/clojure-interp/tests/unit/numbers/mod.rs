//! Unit tests for primitives/numbers.rs.

use super::*;
use clojure_value::pr_str;

fn printed(src: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    pr_str(&it.eval_source("test", src).expect("deve avaliar"))
}

fn failure(src: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.eval_source("test", src).expect_err("deve falhar").msg
}

#[test]
fn bigint_operands_make_bigint_results() {
    assert_eq!(
        printed("(- 18446744073709551616N 1)"),
        "18446744073709551615N"
    );
    assert_eq!(printed("(* 3N 4)"), "12N");
    assert_eq!(printed("(+ 1N Long/MAX_VALUE)"), "9223372036854775808N");
    assert_eq!(printed("(/ 6N 3)"), "2N");
    assert_eq!(printed("(+ 1N 0.5)"), "1.5");
    assert_eq!(printed("(inc 1N)"), "2N");
    assert_eq!(printed("(abs -3N)"), "3N");
    assert_eq!(printed("(- 2N)"), "-2N");
}

#[test]
fn long_overflow_is_an_error_but_bigint_promotes() {
    assert!(failure("(+ Long/MAX_VALUE 1)").contains("overflow em +"));
    assert!(failure("(- Long/MIN_VALUE)").contains("overflow em -"));
    assert_eq!(printed("(- Long/MIN_VALUE 1N)"), "-9223372036854775809N");
    assert!(failure("(* 170141183460469231731687303715884105727N 2)").contains("overflow em *"));
}

#[test]
fn integer_comparison_is_exact() {
    assert_eq!(printed("(> 9223372036854775808N Long/MAX_VALUE)"), "true");
    assert_eq!(
        printed("(== 9223372036854775807 9223372036854775806)"),
        "false"
    );
    assert_eq!(printed("(< -9223372036854775809N Long/MIN_VALUE)"), "true");
    assert_eq!(printed("(max 1 3N 2)"), "3N");
    assert_eq!(printed("(< 1 1.5 2N)"), "true");
    assert_eq!(printed("(= 5N 5)"), "true");
}

#[test]
fn long_double_and_num_convert() {
    assert_eq!(
        printed("[(long 3.9) (long -3.9) (long 42N) (long \\a)]"),
        "[3 -3 42 97]"
    );
    assert_eq!(
        printed("[(double 3) (double 2N) (num 5) (num 1.5)]"),
        "[3.0 2.0 5 1.5]"
    );
    // `num` casts to Number: nil passes, a non-number fails (#1271).
    assert_eq!(printed("(num nil)"), "nil");
    assert!(failure("(num :k)").contains("esperava número"));
    assert!(failure("(long 9223372036854775808N)").contains("fora do intervalo de long"));
    assert!(failure("(long 1e19)").contains("fora do intervalo de long"));
    assert!(failure("(long :k)").contains("long: esperava número"));
    assert_eq!(long_of(&Value::Float(f64::NAN)), Ok(0));
}

#[test]
fn bigint_literals_beyond_128_bits_fail() {
    assert_eq!(bigint_literal("-42"), Ok(-42));
    assert!(bigint_literal("340282366920938463463374607431768211456")
        .unwrap_err()
        .contains("128 bits"));
}

#[test]
fn long_constants_resolve_with_and_without_package() {
    assert_eq!(
        printed("[Long/MAX_VALUE java.lang.Long/MIN_VALUE]"),
        "[9223372036854775807 -9223372036854775808]"
    );
}

#[test]
fn number_predicate_accepts_every_numeric_kind() {
    let mut it = crate::test_support::with_core().expect("core");
    let value = it
        .eval_source(
            "t.clj",
            "[(number? 1) (number? 1.5) (number? 1N) (number? \\a) (number? nil)]",
        )
        .expect("evaluates");
    assert_eq!(
        clojure_value::pr_str(&value),
        "[true true true false false]"
    );
}

#[test]
fn integer_division_takes_bigints_and_clojure_signs() {
    assert_eq!(printed("[(quot 7N 2) (rem 7N 2) (mod 7N 2)]"), "[3N 1N 1N]");
    assert_eq!(
        printed("[(mod 7 -2) (mod -7 2) (mod -7 -2) (mod 0 -2)]"),
        "[-1 1 -1 0]"
    );
    assert_eq!(printed("[(quot -7 2) (rem -7 2) (rem 7 -2)]"), "[-3 -1 1]");
    assert_eq!(printed("(quot Long/MIN_VALUE -1)"), "-9223372036854775808");
    assert_eq!(failure("(mod 1 0)"), "divisão por zero");
    assert_eq!(failure("(quot 1.5 1)"), "operação requer inteiros");
}

#[test]
fn integer_p_accepts_longs_and_bigints_only() {
    assert_eq!(
        printed("[(integer? 1) (integer? 6N) (integer? 1.0) (integer? :a)]"),
        "[true true false false]"
    );
}

#[test]
fn every_comparison_with_nan_is_false_as_on_the_jvm() {
    assert_eq!(
        printed("[(== ##NaN ##NaN) (< ##NaN 1) (>= 1 ##NaN) (<= 1 2 ##NaN) (== 1 1.0)]"),
        "[false false false false true]"
    );
    assert!(failure("(< 1 :a)").contains("keyword"));
}

#[test]
fn char_takes_a_utf16_code_or_a_char() {
    assert!(matches!(char_of(&Value::Int(65)), Ok('A')));
    assert!(matches!(char_of(&Value::Float(97.9)), Ok('a')));
    assert!(matches!(char_of(&Value::Char('z')), Ok('z')));
    assert_eq!(
        char_of(&Value::Int(65536)).unwrap_err(),
        "Value out of range for char: 65536"
    );
    assert!(char_of(&Value::Int(-1)).is_err());
    // A surrogate half is its escape (#1283), whose code is the half again.
    let half = char_of(&Value::Int(0xD800)).expect("metade de surrogate");
    assert_eq!(clojure_value::utf16::char_code(half), 0xD800);
}

#[test]
fn unchecked_long_narrows_as_number_long_value() {
    assert_eq!(
        printed("[(unchecked-long 2.9) (unchecked-long -2.9) (unchecked-long 1e30)]"),
        "[2 -2 9223372036854775807]"
    );
    assert_eq!(
        printed("[(unchecked-long ##NaN) (unchecked-long ##-Inf) (unchecked-long 100000000000000000000N)]"),
        "[0 -9223372036854775808 7766279631452241920]"
    );
    assert!(failure("(unchecked-long \"a\")").contains("unchecked-long"));
}

//! Unit tests for primitives/unchecked.rs.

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
fn two_longs_wrap_in_twos_complement() {
    assert_eq!(
        printed("(unchecked-add Long/MAX_VALUE 2)"),
        "-9223372036854775807"
    );
    assert_eq!(
        printed("(unchecked-subtract Long/MIN_VALUE 1)"),
        "9223372036854775807"
    );
    assert_eq!(printed("(unchecked-multiply Long/MAX_VALUE 2)"), "-2");
    assert_eq!(
        printed("(unchecked-inc Long/MAX_VALUE)"),
        "-9223372036854775808"
    );
    assert_eq!(
        printed("(unchecked-dec Long/MIN_VALUE)"),
        "9223372036854775807"
    );
    assert_eq!(
        printed("(unchecked-negate Long/MIN_VALUE)"),
        "-9223372036854775808"
    );
    assert_eq!(printed("(unchecked-add 2 3)"), "5");
}

#[test]
fn other_operands_follow_the_checked_operators() {
    assert_eq!(printed("(unchecked-add 1.5 1)"), "2.5");
    assert_eq!(printed("(unchecked-inc 6N)"), "7N");
    assert_eq!(printed("(unchecked-multiply 6N 2)"), "12N");
    assert_eq!(printed("(unchecked-negate 1.5)"), "-1.5");
}

#[test]
fn a_wrong_arity_or_operand_fails() {
    assert_eq!(failure("(unchecked-add 1 2 3)"), "esperava 2 argumentos");
    assert!(failure("(unchecked-inc :a)").contains("esperava número"));
}

#[test]
fn unchecked_inc_int_wraps_at_the_int_range() {
    assert_eq!(printed("(unchecked-inc-int 1)"), "2");
    assert_eq!(printed("(unchecked-inc-int 2147483647)"), "-2147483648");
    assert_eq!(printed("(unchecked-inc-int -1)"), "0");
    assert_eq!(printed("(unchecked-inc-int 1.5)"), "2");
    assert!(failure("(unchecked-inc-int 3000000000)").contains("int"));
}

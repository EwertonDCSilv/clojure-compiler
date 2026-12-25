//! Unit tests for primitives/bits.rs.

use super::*;
use clojure_value::pr_str;

fn eval(src: &str) -> Result<Value, String> {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.eval_source("test", src).map_err(|e| e.msg)
}

fn printed(src: &str) -> String {
    pr_str(&eval(src).expect("deve avaliar"))
}

#[test]
fn logical_operations_fold_longs() {
    assert_eq!(
        printed(
            "[(bit-or 12 3) (bit-and 12 10) (bit-xor 12 10) (bit-and-not 12 4) (bit-or 1 2 4)]"
        ),
        "[15 8 6 8 7]"
    );
    assert_eq!(printed("(bit-not 7)"), "-8");
    assert!(eval("(bit-or 1)").unwrap_err().contains("ao menos 2"));
}

#[test]
fn shifts_use_the_low_six_bits_of_the_distance() {
    assert_eq!(
        printed("[(bit-shift-left 1 62) (bit-shift-left 1 64) (bit-shift-right -16 2) (unsigned-bit-shift-right -16 60)]"),
        "[4611686018427387904 1 -4 15]"
    );
}

#[test]
fn single_bit_operations() {
    assert_eq!(
        printed("[(bit-set 0 53) (bit-clear 7 0) (bit-flip 5 1) (bit-test 4 2) (bit-test 4 1)]"),
        "[9007199254740992 6 7 true false]"
    );
    assert!(eval("(bit-test 1)")
        .unwrap_err()
        .contains("requer 2 argumentos"));
}

#[test]
fn non_long_operands_are_rejected() {
    assert!(eval("(bit-or 1N 2)")
        .unwrap_err()
        .contains("não suportada para bigint"));
    assert!(eval("(bit-not 1.0)")
        .unwrap_err()
        .contains("não suportada para float"));
}

#[test]
fn runtime_bits_follow_the_long_statics() {
    // JVM: Long/bitCount, numberOfLeadingZeros, numberOfTrailingZeros, reverse,
    // and the wrapping unchecked arithmetic.
    assert_eq!(
        printed(
            "[(__cljn-bits 12 255 nil) (__cljn-bits 13 1 nil) (__cljn-bits 14 0 nil)
              (__cljn-bits 14 8 nil) (__cljn-bits 15 1 nil) (__cljn-bits 4 0 nil)
              (__cljn-bits 6 -8 1) (__cljn-bits 7 -1 60) (__cljn-bits 8 5 2)
              (__cljn-bits 16 9223372036854775807 1) (__cljn-bits 17 -9223372036854775808 1)
              (__cljn-bits 18 4611686018427387904 4) (__cljn-bits 3 12 4)]"
        ),
        "[8 63 64 3 -9223372036854775808 -1 -4 15 true -9223372036854775808 \
         9223372036854775807 0 8]"
    );
    assert!(eval("(__cljn-bits 99 1 1)").is_err());
    assert!(eval("(__cljn-bits 0 1.5 1)").is_err());
}

#[test]
fn a_boxed_byte_takes_part_as_its_long() {
    let byte = super::super::numbers::boxed_byte(-1);
    assert_eq!(long_bits(&byte), Ok(-1));
    assert!(long_bits(&Value::str("1")).is_err());
}

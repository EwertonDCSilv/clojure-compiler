//! Unit tests for char_literal.rs.

use super::*;

#[test]
fn decodes_one_to_three_octal_digits() {
    assert_eq!(decode_octal_char("o101"), Ok('A'));
    assert_eq!(decode_octal_char("o60"), Ok('0'));
    assert_eq!(decode_octal_char("o7"), Ok('\u{7}'));
}

#[test]
fn accepts_the_range_limits() {
    assert_eq!(decode_octal_char("o0"), Ok('\0'));
    assert_eq!(decode_octal_char("o000"), Ok('\0'));
    assert_eq!(decode_octal_char("o377"), Ok('\u{ff}'));
}

#[test]
fn rejects_in_jvm_precedence_order() {
    // Length is checked before digits, and digits before range.
    assert_eq!(
        decode_octal_char("o9999"),
        Err("4 dígitos; o máximo é 3".to_string())
    );
    assert_eq!(
        decode_octal_char("o48"),
        Err("dígito octal inválido `8`".to_string())
    );
    assert_eq!(
        decode_octal_char("o400"),
        Err("o valor deve estar na faixa [0, 377]".to_string())
    );
    assert_eq!(
        decode_octal_char("o777"),
        Err("o valor deve estar na faixa [0, 377]".to_string())
    );
}

#[test]
fn rejects_non_ascii_digits() {
    assert_eq!(
        decode_octal_char("o1é"),
        Err("dígito octal inválido `é`".to_string())
    );
    assert_eq!(
        decode_octal_char("o١"),
        Err("dígito octal inválido `١`".to_string())
    );
}

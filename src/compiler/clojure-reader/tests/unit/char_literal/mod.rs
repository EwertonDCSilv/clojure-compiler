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

#[test]
fn whole_tokens_decode_names_units_and_single_characters() {
    assert_eq!(decode_char_token("a"), Ok('a'));
    assert_eq!(decode_char_token("u"), Ok('u'));
    assert_eq!(decode_char_token("newline"), Ok('\n'));
    assert_eq!(decode_char_token("u00e9"), Ok('é'));
    assert_eq!(decode_char_token("o101"), Ok('A'));
    assert_eq!(decode_char_token("\u{ffff}"), Ok('\u{ffff}'));
}

#[test]
fn other_tokens_explain_why_they_name_no_char() {
    let error = |token| decode_char_token(token).unwrap_err();
    assert_eq!(error("00"), "nome de caractere desconhecido `\\00`");
    assert_eq!(error("a#"), "nome de caractere desconhecido `\\a#`");
    assert!(error("\u{1f600}").contains("fora do BMP"));
    assert_eq!(
        error("u004"),
        "char unicode inválido `\\u004`: 3 dígitos; esperados 4"
    );
    assert_eq!(
        error("uZZZZ"),
        "char unicode inválido `\\uZZZZ`: dígito hexadecimal inválido `Z`"
    );
    assert!(error("uD83D").ends_with("surrogate UTF-16 não é um caractere"));
    assert!(error("o400").starts_with("caractere octal inválido"));
}

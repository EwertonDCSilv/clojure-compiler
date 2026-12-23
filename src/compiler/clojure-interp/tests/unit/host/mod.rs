//! Unit tests for the build-time host natives.

use super::*;

#[test]
fn parse_int_reads_signed_digits_in_a_radix() {
    assert_eq!(parse_int("21", 10), Ok(21));
    assert_eq!(parse_int("+7", 10), Ok(7));
    assert_eq!(parse_int("-ff", 16), Ok(-255));
    assert_eq!(parse_int("z", 36), Ok(35));
    assert_eq!(parse_int("-2147483648", 10), Ok(-2_147_483_648));
}

#[test]
fn parse_int_rejects_what_java_rejects() {
    let message = |text: &str| format!("For input string: \"{text}\"");
    assert_eq!(parse_int("2147483648", 10), Err(message("2147483648")));
    assert_eq!(parse_int("12a", 10), Err(message("12a")));
    assert_eq!(parse_int("", 10), Err(message("")));
    assert_eq!(parse_int("-", 10), Err(message("-")));
    assert_eq!(parse_int(" 1", 10), Err(message(" 1")));
    assert!(parse_int("1", 37).unwrap_err().contains("radix"));
    assert!(parse_int("1", 1).unwrap_err().contains("radix"));
}

fn expanded(src: &str) -> Option<String> {
    let form = clojure_reader::read_all(0, src)
        .expect("deve ler")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("esperava lista");
    };
    let Form::Symbol(head) = &items[0].node else {
        panic!("esperava símbolo");
    };
    let expansion = expand_macro(&head.name, &items[1..], form.span, "t".into())?;
    Some(clojure_value::pr_str(&crate::form_to_value(&expansion)))
}

#[test]
fn conditional_bindings_test_a_fresh_local_once() {
    let if_let = expanded("(if-let [x v] a b)").unwrap();
    assert_eq!(if_let, "(let* [t v] (if t (let [x t] a) b))");
    let if_some = expanded("(if-some [x v] a)").unwrap();
    assert_eq!(
        if_some,
        "(let* [t v] (if (clojure.core/nil? t) nil (let [x t] a)))"
    );
    let when_some = expanded("(when-some [x v] a b)").unwrap();
    assert_eq!(
        when_some,
        "(let* [t v] (if (clojure.core/nil? t) nil (let [x t] (do a b))))"
    );
}

#[test]
fn malformed_conditional_bindings_do_not_expand() {
    assert_eq!(expanded("(if-let [x v] a b c)"), None);
    assert_eq!(expanded("(if-let [x v])"), None);
    assert_eq!(expanded("(if-some [x] a)"), None);
    assert_eq!(expanded("(when-some x a)"), None);
}

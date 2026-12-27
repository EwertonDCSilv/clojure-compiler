//! Unit tests for reading.rs: the build-time `read-string`.

use super::*;

fn read(text: &str) -> Result<Value, String> {
    read_string(&[Value::Str(text.into())])
}

#[test]
fn the_first_form_is_read_as_data() {
    assert_eq!(read("42 43"), Ok(Value::Int(42)));
}

#[test]
fn an_invalid_subsequent_form_is_not_read() {
    assert_eq!(read("42 ["), Ok(Value::Int(42)));
    assert_eq!(
        read("a^b").map(|x| clojure_value::pr_str(&x)),
        Ok("a".into())
    );
}

#[test]
fn text_without_a_form_is_an_eof_error() {
    assert_eq!(
        read("  ; nothing"),
        Err("read-string: EOF durante a leitura".to_string())
    );
}

#[test]
fn reader_eval_is_rejected_with_its_diagnostic() {
    let error = read("#=(+ 1 2)").unwrap_err();
    assert!(error.starts_with("read-string: E0032: "), "{error}");
}

#[test]
fn a_non_string_argument_is_rejected() {
    assert_eq!(
        read_string(&[Value::Int(1)]),
        Err("read-string requer uma string".to_string())
    );
    assert_eq!(
        read_string(&[]),
        Err("read-string requer uma string".to_string())
    );
}

fn read_edn(text: &str) -> String {
    clojure_value::pr_str(&read_edn_tagged(&[Value::Str(text.into())]).expect("a string"))
}

#[test]
fn edn_tags_become_markers_innermost_first() {
    assert_eq!(
        read_edn("#a/b [#inst \"2020\" 1] 2"),
        "[(clojure.core/__cljn-edn-tag a/b [(clojure.core/__cljn-edn-tag inst \"2020\") 1])]"
    );
    assert_eq!(read_edn("{:k 1}"), "[{:k 1}]");
}

#[test]
fn edn_discards_clojure_only_reader_macros() {
    assert_eq!(read_edn("'x"), "['x]");
    for text in ["@x", "~x", "#'x", "x@y", "#\"a\"", "::x", "#? (:clj 1)"] {
        assert_eq!(read_edn(text), "nil", "{text}");
    }
}

#[test]
fn edn_without_a_form_is_nil_and_malformed_text_is_rejected() {
    assert_eq!(read_edn("  "), "[nil]");
    assert_eq!(read_edn("[1"), "nil");
    assert!(read_edn_tagged(&[Value::Int(1)]).is_err());
}

#[test]
fn edn_read_string_applies_the_readers_and_throws_for_malformed_text() {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    let src = "(__cljn-read-string-tagged \"[#a/b 1 #c 2]\" (fn [t v] [t v]))";
    let value = it.eval_source("test", src).expect("deve avaliar");
    assert_eq!(clojure_value::pr_str(&value), "[[a/b 1] [c 2]]");
    assert!(it
        .eval_source("test", "(__cljn-read-string-tagged \"[\" vector)")
        .is_err());
}

#[test]
fn separators_and_comments_are_skipped() {
    assert_eq!(skip_separators(" ,\t; c\n x", 0), 8);
    assert_eq!(skip_separators("x", 0), 0);
    assert_eq!(skip_separators("; only", 0), 6);
    assert_eq!(skip_separators("ab", 5), 2);
}

#[test]
fn a_form_is_read_from_a_position() {
    let (value, end) = read_form_at("1 [2 3] 4", 1, Syntax::Clojure).expect("a form");
    assert_eq!(clojure_value::pr_str(&value), "[2 3]");
    assert_eq!(end, 7);
    assert_eq!(read_form_at("1 ", 1, Syntax::Clojure), None);
    assert_eq!(read_form_at("é", 1, Syntax::Clojure), None);
}

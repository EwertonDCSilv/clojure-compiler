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

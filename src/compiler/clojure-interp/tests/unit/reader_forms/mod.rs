//! Unit tests for reader_forms.rs: reading forms from native readers
//! (#1363).

use super::*;
use std::rc::Rc;

fn reader_over(text: &str) -> Rc<HostObject> {
    let value = char_readers::new_reader("java.io.StringReader", Value::str(text));
    char_readers::reader(&value).expect("a reader")
}

fn printed(value: &Value) -> String {
    clojure_value::pr_str(value)
}

#[test]
fn forms_are_read_in_order_until_the_end() {
    let r = reader_over("{:a 1} [2]\n ; done\n");
    assert!(!at_eof(&r));
    assert_eq!(printed(&read_form(&r, Syntax::Clojure)), "[{:a 1}]");
    assert_eq!(printed(&read_form(&r, Syntax::Clojure)), "[[2]]");
    assert!(at_eof(&r));
}

#[test]
fn edn_tags_are_marked() {
    let r = reader_over("#x 1");
    assert_eq!(
        printed(&read_form(&r, Syntax::TaggedEdn)),
        "[(clojure.core/__cljn-edn-tag x 1)]"
    );
}

#[test]
fn rejected_text_reads_nil_and_stays_in_place() {
    let r = reader_over(" (1");
    assert_eq!(read_form(&r, Syntax::Clojure), Value::Nil);
    assert_eq!(char_readers::position(&r), 0);
}

#[test]
fn a_byte_input_stream_is_at_its_end_and_reads_nil() {
    let bytes = super::super::byte_arrays::octet_array(b"1");
    let value = char_readers::new_reader("java.io.ByteArrayInputStream", bytes);
    let r = char_readers::reader(&value).expect("a reader");
    assert!(at_eof(&r));
    assert_eq!(read_form(&r, Syntax::Clojure), Value::Nil);
}

#[test]
fn a_value_that_is_not_a_reader_is_rejected() {
    assert_eq!(
        with_reader(&[Value::Int(1)], "reader-eof?").err(),
        Some("reader-eof?: esperava reader".to_string())
    );
}

//! Unit tests for writer.rs: the output targets of `*out*` and `*err*`
//! (#1195).

use crate::{pr_str, print_str, Value, Writer};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn a_string_writer_prints_its_text_and_streams_their_class() {
    let buffer = Writer::Buffer(RefCell::new("abc".to_string()));
    assert_eq!(buffer.text().as_deref(), Some("abc"));
    assert_eq!(buffer.class_name(), "java.io.StringWriter");
    let value = Value::Writer(Rc::new(buffer));
    assert_eq!(print_str(&value), "abc");
    assert_eq!(pr_str(&value), "#object[java.io.StringWriter]");
    for stream in [Writer::Stdout, Writer::Stderr] {
        assert_eq!(stream.text(), None);
        let value = Value::Writer(Rc::new(stream));
        assert_eq!(print_str(&value), "#object[java.io.PrintWriter]");
        assert_eq!(value.type_name(), "writer");
    }
}

#[test]
fn writers_compare_by_identity() {
    let out = Rc::new(Writer::Stdout);
    assert_eq!(
        Value::Writer(Rc::clone(&out)),
        Value::Writer(Rc::clone(&out))
    );
    assert_ne!(Value::Writer(out), Value::Writer(Rc::new(Writer::Stdout)));
}

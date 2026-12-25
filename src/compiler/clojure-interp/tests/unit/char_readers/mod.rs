//! Unit tests for char_readers.rs: the runtime's native character readers
//! (#1358).

use super::*;

fn open_reader(text: &str) -> Rc<HostObject> {
    reader(&new_reader(READER_CLASS, Value::str(text))).expect("a reader")
}

fn printed(value: Value) -> String {
    clojure_value::pr_str(&value)
}

#[test]
fn read_char_steps_through_scalars_and_ends_with_nil() {
    let r = open_reader("aé😀");
    let chars: Vec<String> = (0..4).map(|_| printed(read_char(&r))).collect();
    assert_eq!(chars, ["\\a", "\\é", "\\😀", "nil"]);
}

#[test]
fn unread_pushes_back_one_char_after_a_read() {
    let r = open_reader("xy");
    assert_eq!(unread(&r, 'q'), Value::Bool(false));
    assert_eq!(read_char(&r), Value::Char('x'));
    assert_eq!(unread(&r, 'z'), Value::Bool(true));
    assert_eq!(read_char(&r), Value::Char('z'));
    assert_eq!(read_char(&r), Value::Char('y'));
}

#[test]
fn read_line_consumes_the_newline_and_prefixes_the_pushback() {
    let r = open_reader("ab\ncd");
    assert_eq!(printed(read_line(&r)), "\"ab\"");
    assert_eq!(read_char(&r), Value::Char('c'));
    unread(&r, 'C');
    assert_eq!(printed(read_line(&r)), "\"Cd\"");
    assert_eq!(read_line(&r), Value::Nil);
    assert_eq!(printed(read_line(&open_reader("\n"))), "\"\"");
}

#[test]
fn predicates_tell_readers_writers_and_other_values_apart() {
    let r = new_reader(READER_CLASS, Value::str("t"));
    assert_eq!(stream_closed(Some(&r)), Value::Bool(false));
    assert_eq!(stream_closed(Some(&Value::Int(1))), Value::Nil);
    assert!(closeable(Some(&r)));
    assert!(!closeable(Some(&Value::Writer(Rc::new(Writer::Stdout)))));
    assert!(reader(&Value::Int(1)).is_none());
    let renamed = with_class(&reader(&r).expect("a reader"), "java.io.StringReader");
    assert!(matches!(&renamed, Value::Host(object) if object.class == "java.io.StringReader"));
    assert!(reader(&renamed).is_some());
}

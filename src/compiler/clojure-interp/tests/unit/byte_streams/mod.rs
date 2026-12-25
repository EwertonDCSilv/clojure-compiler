//! Unit tests for byte_streams.rs: the runtime's native byte streams
//! (#1363).

use super::*;

fn stream_over(octets: &[u8]) -> Rc<HostObject> {
    let bytes = byte_arrays::octet_array(octets);
    input(&char_readers::new_reader(INPUT_CLASS, bytes)).expect("a byte input stream")
}

fn octets(value: &Value) -> Vec<u8> {
    byte_arrays::raw_bytes(value).expect("a byte array")
}

#[test]
fn read_bytes_advances_and_stops_at_the_end() {
    let stream = stream_over(&[1, 200, 3]);
    assert_eq!(octets(&read_bytes(&stream, 2).unwrap()), [1, 200]);
    assert_eq!(octets(&read_bytes(&stream, 5).unwrap()), [3]);
    assert!(octets(&read_bytes(&stream, 1).unwrap()).is_empty());
}

#[test]
fn a_negative_count_reads_nothing() {
    let stream = stream_over(&[7]);
    assert!(octets(&read_bytes(&stream, -1).unwrap()).is_empty());
    assert_eq!(octets(&read_bytes(&stream, 1).unwrap()), [7]);
}

#[test]
fn only_a_reader_over_bytes_is_a_byte_input_stream() {
    let text = char_readers::new_reader(INPUT_CLASS, Value::str("abc"));
    assert!(input(&text).is_none());
    assert!(input(&Value::Int(1)).is_none());
    let bytes = byte_arrays::octet_array(b"x");
    assert!(input(&char_readers::new_reader(INPUT_CLASS, bytes)).is_some());
}

#[test]
fn written_bytes_come_back_as_a_copy() {
    let stream = Writer::Bytes(RefCell::default());
    let bytes = byte_arrays::octet_array(&[0, 255]);
    assert_eq!(write_bytes(&stream, &bytes), Ok(Value::Nil));
    let copy = output_bytes(&stream).unwrap();
    write_bytes(&stream, &bytes).unwrap();
    assert_eq!(octets(&copy), [0, 255]);
    assert_eq!(octets(&output_bytes(&stream).unwrap()), [0, 255, 0, 255]);
}

#[test]
fn a_string_writer_takes_bytes_as_utf8_text() {
    let writer = Writer::Buffer(RefCell::default());
    write_bytes(&writer, &byte_arrays::octet_array("é".as_bytes())).unwrap();
    assert_eq!(writer.text().as_deref(), Some("é"));
    assert_eq!(octets(&output_bytes(&writer).unwrap()), "é".as_bytes());
}

#[test]
fn standard_streams_and_non_bytes_are_rejected() {
    let bytes = byte_arrays::octet_array(b"a");
    assert!(write_bytes(&Writer::Stdout, &bytes).is_err());
    assert!(output_bytes(&Writer::Stderr).is_err());
    let stream = Writer::Bytes(RefCell::default());
    assert_eq!(
        write_bytes(&stream, &Value::str("a")),
        Err("write-bytes!: esperava bytes".to_string())
    );
}

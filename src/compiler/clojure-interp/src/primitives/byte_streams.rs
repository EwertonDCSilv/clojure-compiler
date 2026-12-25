//! The runtime's native byte streams (`runtime/130_io.c`) in the bootstrap
//! interpreter (#1363), which the compiled core's `ByteArrayInputStream`,
//! `ByteArrayOutputStream`, `OutputStreamWriter`, `PushbackInputStream`,
//! the piped streams and the `java.nio` channel views build on.
//!
//! A byte input stream is a native reader (`super::char_readers`) of class
//! `java.io.ByteArrayInputStream` whose text slot holds the byte array it
//! reads and whose position counts bytes, so `reader?`, `close` and
//! `closeable?` hold for it as for the runtime's `RD_BYTES` readers. A byte
//! output stream is a [`Writer::Bytes`]: text the printing functions or
//! `write-to` send to it is appended as UTF-8, as through the JVM's
//! `OutputStreamWriter`.
//!
//! INVARIANT: the semantics match `cljn_byte_input_stream`,
//! `cljn_byte_output_stream`, `cljn_read_bytes`, `cljn_write_bytes`,
//! `cljn_output_bytes`, `cljn_byte_input_p` and `cljn_byte_output_p`; a
//! change there must change this module too.

use super::{byte_arrays, char_readers, install_fn};
use crate::Interp;
use clojure_value::{HostObject, PVec, Value, Writer};
use std::cell::RefCell;
use std::rc::Rc;

/// The class of a byte input stream.
const INPUT_CLASS: &str = "java.io.ByteArrayInputStream";

/// Installs the byte stream primitives.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "byte-input-stream", |args| match args {
        [bytes] if byte_arrays::byte_items(bytes).is_ok() => {
            Ok(char_readers::new_reader(INPUT_CLASS, bytes.clone()))
        }
        _ => Err("byte-input-stream: esperava bytes".to_string()),
    });
    install_fn(it, "byte-output-stream", |_| {
        Ok(Value::Writer(Rc::new(Writer::Bytes(RefCell::default()))))
    });
    install_fn(it, "read-bytes", |args| match args {
        [stream, Value::Int(n)] => {
            let object = input(stream).ok_or("read-bytes: esperava reader")?;
            read_bytes(&object, *n)
        }
        _ => Err("read-bytes: esperava reader e n inteiro".to_string()),
    });
    install_fn(it, "write-bytes!", |args| match args {
        [Value::Writer(writer), bytes] => write_bytes(writer, bytes),
        _ => Err("write-bytes!: esperava writer".to_string()),
    });
    install_fn(it, "output-bytes", |args| match args {
        [Value::Writer(writer)] => output_bytes(writer),
        _ => Err("output-bytes: esperava writer".to_string()),
    });
    install_fn(it, "byte-input?", |args| {
        Ok(Value::Bool(args.first().and_then(input).is_some()))
    });
    install_fn(it, "byte-output?", |args| {
        Ok(Value::Bool(matches!(args, [Value::Writer(writer)]
            if matches!(**writer, Writer::Bytes(_)))))
    });
}

/// The reader object of byte input stream `value`, or `None` for another
/// value, a character reader included.
fn input(value: &Value) -> Option<Rc<HostObject>> {
    let object = char_readers::reader(value)?;
    let source = object.slot(char_readers::TEXT)?;
    byte_arrays::byte_items(&source).ok().map(|_| object)
}

/// `(read-bytes r n)`: a new byte array of the next `n` bytes of `object`,
/// fewer at its end and none for a negative `n`, advancing past them.
///
/// # Errors
///
/// None in practice: [`input`] proved that the source is a byte array.
fn read_bytes(object: &HostObject, n: i64) -> Result<Value, String> {
    let source = object.slot(char_readers::TEXT).unwrap_or(Value::Nil);
    let items = byte_arrays::byte_items(&source)?;
    let start = char_readers::position(object).min(items.len());
    let wanted = usize::try_from(n).unwrap_or(0);
    let end = start + wanted.min(items.len() - start);
    let read: PVec = (start..end).filter_map(|i| items.get(i).cloned()).collect();
    char_readers::advance(object, end);
    Ok(byte_arrays::byte_array(read))
}

/// `(write-bytes! w b)`: appends the bytes of `bytes` to byte output stream
/// `writer`, or their UTF-8 text to a string writer, and returns nil.
///
/// # Errors
///
/// When `bytes` is not a byte array or `writer` is a standard stream, which
/// the interpreter captures as text.
fn write_bytes(writer: &Writer, bytes: &Value) -> Result<Value, String> {
    let octets = byte_arrays::raw_bytes(bytes).map_err(|_| "write-bytes!: esperava bytes")?;
    match writer {
        Writer::Bytes(buffer) => buffer.borrow_mut().extend_from_slice(&octets),
        Writer::Buffer(text) => text
            .borrow_mut()
            .push_str(&String::from_utf8_lossy(&octets)),
        Writer::Stdout | Writer::Stderr => {
            return Err("write-bytes!: esperava byte output stream".to_string())
        }
    }
    Ok(Value::Nil)
}

/// `(output-bytes w)`: a copy of the bytes written to byte output stream
/// `writer`, or of a string writer's text as UTF-8.
///
/// # Errors
///
/// When `writer` is a standard stream.
fn output_bytes(writer: &Writer) -> Result<Value, String> {
    let octets = match writer {
        Writer::Bytes(buffer) => buffer.borrow().clone(),
        Writer::Buffer(text) => text.borrow().as_bytes().to_vec(),
        Writer::Stdout | Writer::Stderr => {
            return Err("output-bytes: esperava byte output stream".to_string())
        }
    };
    Ok(byte_arrays::octet_array(&octets))
}

#[cfg(test)]
#[path = "../../tests/unit/byte_streams/mod.rs"]
mod tests;

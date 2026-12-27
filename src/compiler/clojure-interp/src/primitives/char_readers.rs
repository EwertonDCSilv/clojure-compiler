//! The runtime's native character readers (`runtime/85_writers.c`), which the
//! compiled core's `StringReader`, `PushbackReader`, `with-in-str` and
//! reader functions build on (#1358).
//!
//! A reader is a host object of class
//! `clojure.lang.LineNumberingPushbackReader`, the class of `with-in-str`'s
//! `*in*`, whose slots hold [`MARKER`], the text, the byte position of the
//! next character, the pushed-back character or nil, the closed flag and
//! whether the reader can refill from standard input.
//! `__cljn-reader-class!` gives a reader of another class with the same
//! state, since a host object's class is fixed here; the runtime changes the
//! class in place. Characters are Unicode scalars, as the runtime decodes
//! UTF-8. `close` marks a reader closed and leaves any other value alone:
//! the interpreter's writers have no closed state. A byte input stream
//! (`super::byte_streams`, #1363) is a native reader whose text slot holds
//! a byte array, so `reader?`, `close`, `stream-closed` and `closeable?` hold
//! for it as for the runtime's `RD_BYTES` readers.
//!
//! INVARIANT: the semantics match `cljn_string_reader`, `cljn_read_char_from`,
//! `cljn_read_line_from` and `cljn_unread_char_to`; a change there must
//! change this module too.

use super::install_fn;
use crate::Interp;
use clojure_value::{HostObject, Text, Value, Writer};
use std::rc::Rc;

/// The class of a new reader.
const READER_CLASS: &str = "clojure.lang.LineNumberingPushbackReader";
/// The value of slot 0 of every native reader.
const MARKER: &str = "__cljn-native-reader";
/// Slot of the text, or the byte array of a byte input stream.
pub(super) const TEXT: usize = 1;
/// Slot of the byte position of the next character.
const POSITION: usize = 2;
/// Slot of the pushed-back character, or nil.
const PUSHBACK: usize = 3;
/// Slot of the closed flag.
const CLOSED: usize = 4;
/// Whether the reader can refill its buffer from standard input.
const STDIN: usize = 5;

/// Installs the character reader primitives.
pub(super) fn install(it: &mut Interp) {
    let input = new_reader(READER_CLASS, Value::str(""));
    if let Value::Host(object) = &input {
        object.set_slot(STDIN, Value::Bool(true));
    }
    it.define("clojure.core/*in*", input.clone());
    it.define("*in*", input);
    install_fn(it, "string-reader", |args| match args {
        [Value::Str(text)] => Ok(new_reader(READER_CLASS, Value::Str(text.clone()))),
        _ => Err("with-in-str: esperava string".to_string()),
    });
    install_fn(it, "reader?", |args| {
        Ok(Value::Bool(args.first().and_then(reader).is_some()))
    });
    install_fn(it, "read-char-from", |args| {
        with_reader(args, "read-char", |object| {
            if !matches!(object.slot(PUSHBACK), Some(Value::Char(_))) {
                refill_stdin(object)?;
            }
            Ok(read_char(object))
        })
    });
    install_fn(it, "read-line-from", read_line_from);
    install_fn(it, "cljn.io/read-line", read_line_from);
    install_fn(it, "unread-char-to", |args| match args {
        [r, Value::Char(c)] => with_reader(std::slice::from_ref(r), "unread-char", |r| {
            Ok(unread(r, *c))
        }),
        _ => Err("unread-char: esperava reader e char".to_string()),
    });
    install_fn(it, "close", |args| {
        if let Some(object) = args.first().and_then(reader) {
            object.set_slot(CLOSED, Value::Bool(true));
        }
        Ok(Value::Nil)
    });
    install_fn(it, "stream-closed", |args| Ok(stream_closed(args.first())));
    install_fn(it, "closeable?", |args| {
        Ok(Value::Bool(closeable(args.first())))
    });
    install_fn(it, "__cljn-reader-class!", |args| match args {
        [r, Value::Symbol(class)] => Ok(reader(r).map_or_else(
            || r.clone(),
            |object| with_class(&object, &class.to_string()),
        )),
        [r, _] => Ok(r.clone()),
        _ => Err("__cljn-reader-class! requer um reader e uma classe".to_string()),
    });
}

/// A native reader of class `class` at the start of `text`, a string or,
/// for a byte input stream, a byte array.
pub(super) fn new_reader(class: &str, text: Value) -> Value {
    let slots = vec![
        Value::keyword(clojure_syntax::Name::simple(MARKER)),
        text,
        Value::Int(0),
        Value::Nil,
        Value::Bool(false),
        Value::Bool(false),
    ];
    Value::Host(Rc::new(HostObject::new(class, slots)))
}

/// The host object of native reader `value`, or `None` for another value.
pub(super) fn reader(value: &Value) -> Option<Rc<HostObject>> {
    match value.unmeta() {
        Value::Host(object) => match object.slot(0) {
            Some(Value::Keyword(name)) if name.name == MARKER && name.ns.is_none() => {
                Some(Rc::clone(object))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Whether `value` is a native reader, which the compiled core does not see
/// as a host object.
pub(super) fn is_native_reader(value: &Value) -> bool {
    reader(value).is_some()
}

/// A reader of class `class` with the state of `object`.
fn with_class(object: &HostObject, class: &str) -> Value {
    let slots = (0..=STDIN)
        .map(|i| object.slot(i).unwrap_or(Value::Nil))
        .collect();
    Value::Host(Rc::new(HostObject::new(class, slots)))
}

/// Applies `step` to the reader of `args`.
///
/// # Errors
///
/// Fails, as the runtime aborts, when the first argument is not a reader.
fn with_reader(
    args: &[Value],
    operation: &str,
    step: impl FnOnce(&HostObject) -> Result<Value, String>,
) -> Result<Value, String> {
    let object = args
        .first()
        .and_then(reader)
        .ok_or_else(|| format!("{operation}: esperava reader"))?;
    step(&object)
}

/// Reads a line from the explicit reader argument.
fn read_line_from(args: &[Value]) -> Result<Value, String> {
    with_reader(args, "read-line", |object| {
        refill_stdin(object)?;
        Ok(read_line(object))
    })
}

/// Refills an exhausted standard-input buffer on demand, preserving line breaks.
fn refill_stdin(object: &HostObject) -> Result<(), String> {
    if object.slot(STDIN) != Some(Value::Bool(true)) {
        return Ok(());
    }
    let (text, position) = text_at(object);
    if position < text.len() || object.slot(CLOSED) == Some(Value::Bool(true)) {
        return Ok(());
    }
    let mut line = String::new();
    let bytes = std::io::stdin()
        .read_line(&mut line)
        .map_err(|error| format!("erro ao ler entrada padrão: {error}"))?;
    if bytes == 0 {
        object.set_slot(STDIN, Value::Bool(false));
    } else {
        if line.contains('\r') {
            line = line.replace("\r\n", "\n").replace('\r', "\n");
        }
        object.set_slot(TEXT, Value::str(line));
        advance(object, 0);
    }
    Ok(())
}

/// The text and the byte position of the next character of `object`.
fn text_at(object: &HostObject) -> (Text, usize) {
    let text = match object.slot(TEXT) {
        Some(Value::Str(text)) => text,
        _ => Text::from(""),
    };
    (text, position(object))
}

/// The position of the next character, or byte, of `object`.
pub(super) fn position(object: &HostObject) -> usize {
    match object.slot(POSITION) {
        Some(Value::Int(n)) => usize::try_from(n).unwrap_or(0),
        _ => 0,
    }
}

/// Takes the pushed-back character of `object`, if any.
fn take_pushback(object: &HostObject) -> Option<char> {
    let pushed = object.slot(PUSHBACK);
    object.set_slot(PUSHBACK, Value::Nil);
    match pushed {
        Some(Value::Char(c)) => Some(c),
        _ => None,
    }
}

/// Moves `object` to byte position `position`.
pub(super) fn advance(object: &HostObject, position: usize) {
    object.set_slot(
        POSITION,
        Value::Int(i64::try_from(position).unwrap_or(i64::MAX)),
    );
}

/// `(read-char-from r)`: the pushed-back character, else the next one, or
/// nil at the end of the text.
fn read_char(object: &HostObject) -> Value {
    if let Some(c) = take_pushback(object) {
        return Value::Char(c);
    }
    let (text, position) = text_at(object);
    match text.get(position..).and_then(|rest| rest.chars().next()) {
        Some(c) => {
            advance(object, position + c.len_utf8());
            Value::Char(c)
        }
        None => Value::Nil,
    }
}

/// `(read-line-from r)`: the text up to the next newline, which is consumed,
/// after the pushed-back character, or nil at the end of the text.
fn read_line(object: &HostObject) -> Value {
    let prefix = take_pushback(object);
    let (text, position) = text_at(object);
    let rest = text.get(position..).unwrap_or("");
    if prefix.is_none() && rest.is_empty() {
        return Value::Nil;
    }
    let (line, consumed) = match rest.find('\n') {
        Some(end) => (&rest[..end], end + 1),
        None => (rest, rest.len()),
    };
    advance(object, position + consumed);
    let mut out = prefix.map(String::from).unwrap_or_default();
    out.push_str(line);
    Value::str(out)
}

/// `(unread-char-to r c)`: pushes `c` back, true unless nothing was read yet.
fn unread(object: &HostObject, c: char) -> Value {
    let (_, position) = text_at(object);
    if position == 0 && matches!(object.slot(PUSHBACK), Some(Value::Nil) | None) {
        return Value::Bool(false);
    }
    object.set_slot(PUSHBACK, Value::Char(c));
    Value::Bool(true)
}

/// `(stream-closed x)`: a reader's closed flag, false for a writer, which
/// the interpreter does not close, and nil for another value.
fn stream_closed(value: Option<&Value>) -> Value {
    match value {
        Some(Value::Writer(_)) => Value::Bool(false),
        Some(other) => reader(other).map_or(Value::Nil, |object| {
            object.slot(CLOSED).unwrap_or(Value::Bool(false))
        }),
        None => Value::Nil,
    }
}

/// `(closeable? x)`: true for a reader, a string writer and a byte output
/// stream, which `cljn.io/close!` may close, false for the standard streams.
fn closeable(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Writer(writer)) => matches!(**writer, Writer::Buffer(_) | Writer::Bytes(_)),
        Some(other) => reader(other).is_some(),
        None => false,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/char_readers/mod.rs"]
mod tests;

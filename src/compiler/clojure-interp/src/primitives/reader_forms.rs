//! Reading forms from the native character readers (`runtime/140_reader.c`)
//! in the bootstrap interpreter (#1363): the primitives behind `read` and
//! `clojure.edn/read` of a `StringReader`, a `PushbackReader` or an
//! `InputStreamReader` over a byte input stream.
//!
//! `reader-eof?` skips the separators at a reader's position, as
//! `cljn_reader_eof` does, and tells whether the text ends there.
//! `__cljn-read-form-from` and `__cljn-read-edn-from` read the form at the
//! position with [`crate::reading::read_form_at`] and advance past it; they
//! return `[v]`, or nil for text the reader rejects, which `core.clj`'s
//! `read-from` and `__cljn-read-from-tagged` throw as
//! `{:kind :invalid-input}`, since a native cannot throw a map or call the
//! tag function. The pushed-back character is ignored, as the runtime does.
//!
//! INVARIANT: the semantics match `cljn_reader_eof`, `cljn_read_from` and
//! `cljn_read_from_tagged`; a change there must change this module too.

use super::{char_readers, install_fn};
use crate::reading::{self, Syntax};
use crate::Interp;
use clojure_value::{HostObject, PVec, Value};

/// Installs the form-reading primitives.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "reader-eof?", |args| {
        with_reader(args, "reader-eof?").map(|object| Value::Bool(at_eof(&object)))
    });
    install_fn(it, "__cljn-read-form-from", |args| {
        let object = with_reader(args, "read-from")?;
        Ok(read_form(&object, Syntax::Clojure))
    });
    install_fn(it, "__cljn-read-edn-from", |args| {
        let object = with_reader(args, "read-from")?;
        Ok(read_form(&object, Syntax::TaggedEdn))
    });
}

/// The native reader that `args` holds.
///
/// # Errors
///
/// Fails, as the runtime aborts, when `args` is not one reader.
fn with_reader(args: &[Value], operation: &str) -> Result<std::rc::Rc<HostObject>, String> {
    match args {
        [value] => {
            char_readers::reader(value).ok_or_else(|| format!("{operation}: esperava reader"))
        }
        _ => Err(format!("{operation} requer um reader")),
    }
}

/// The text of `object`, or `None` for a byte input stream.
fn text_of(object: &HostObject) -> Option<clojure_value::Text> {
    match object.slot(char_readers::TEXT) {
        Some(Value::Str(text)) => Some(text),
        _ => None,
    }
}

/// `(reader-eof? r)`: whether only separators remain in `object`, which
/// moves past them; true for a byte input stream, which has no text.
fn at_eof(object: &HostObject) -> bool {
    let Some(text) = text_of(object) else {
        return true;
    };
    let position = reading::skip_separators(&text, char_readers::position(object));
    char_readers::advance(object, position);
    position >= text.len()
}

/// `[v]` for the form `v` at the position of `object`, which moves past it,
/// or nil, leaving it in place, for text the reader rejects or a byte input
/// stream.
fn read_form(object: &HostObject, syntax: Syntax) -> Value {
    let Some(text) = text_of(object) else {
        return Value::Nil;
    };
    match reading::read_form_at(&text, char_readers::position(object), syntax) {
        Some((value, end)) => {
            char_readers::advance(object, end);
            Value::Vector(PVec::from(vec![value]))
        }
        None => Value::Nil,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/reader_forms/mod.rs"]
mod tests;

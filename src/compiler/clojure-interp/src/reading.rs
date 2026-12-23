//! `read-string` of the bootstrap interpreter (#1123).
//!
//! A macro body reads text with the compiler's own reader, so it accepts the
//! same syntax as source files and rejects reader eval (`#=`) with the same
//! diagnostic. The first form of the text becomes data as a quoted form
//! would. Unlike the JVM, the whole text must read: a malformed form after the
//! first one is an error too.

use crate::to_form::form_to_value;
use crate::Interp;
use clojure_value::{NativeFn, Value};

/// Installs `read-string` and its `clojure.core` name.
pub(crate) fn install(it: &mut Interp) {
    for name in ["read-string", "clojure.core/read-string"] {
        it.define(name, Value::Native(NativeFn::new(name, read_string)));
    }
}

/// `(read-string s)`: the first form of `s` as data.
///
/// # Errors
///
/// Fails for a non-string argument, text without a form, and text the reader
/// rejects, quoting the reader's diagnostic code and message.
fn read_string(args: &[Value]) -> Result<Value, String> {
    let [Value::Str(text)] = args else {
        return Err("read-string requer uma string".to_string());
    };
    let forms = clojure_reader::read_all(0, text).map_err(|diagnostics| {
        diagnostics.items.first().map_or_else(
            || "read-string: erro de leitura".to_string(),
            |first| format!("read-string: {}: {}", first.code, first.message),
        )
    })?;
    forms
        .first()
        .map(form_to_value)
        .ok_or_else(|| "read-string: EOF durante a leitura".to_string())
}

#[cfg(test)]
#[path = "../tests/unit/reading/mod.rs"]
mod tests;

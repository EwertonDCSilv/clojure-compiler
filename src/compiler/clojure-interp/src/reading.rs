//! `read-string` of the bootstrap interpreter (#1123).
//!
//! A macro body reads text with the compiler's own reader, so it accepts the
//! same syntax as source files and rejects reader eval (`#=`) with the same
//! diagnostic. The first form of the text becomes data as a quoted form
//! would. Unlike the JVM, the whole text must read: a malformed form after the
//! first one is an error too.
//!
//! `__cljn-read-edn-tagged` reads the first form of an EDN text for the
//! runtime's `__cljn-read-string-tagged` (`140_reader.c`, #1358), which
//! `clojure.edn/read-string` calls: every `#tag value`, `#inst` and `#uuid`
//! included, becomes the marker list `(clojure.core/__cljn-edn-tag tag
//! value)`, which `core.clj` replaces with the result of the tag function,
//! innermost first, since a native cannot call it.

use crate::to_form::form_to_value;
use crate::Interp;
use clojure_diagnostics::Diagnostic;
use clojure_reader::{DataReaders, FormReader};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{NativeFn, PVec, Value};

/// The head of the marker list of a tagged literal.
const TAG_MARKER: &str = "__cljn-edn-tag";

/// Installs `read-string` and its `clojure.core` name.
pub(crate) fn install(it: &mut Interp) {
    for name in ["read-string", "clojure.core/read-string"] {
        it.define(name, Value::Native(NativeFn::new(name, read_string)));
    }
    let name = "__cljn-read-edn-tagged";
    it.define(name, Value::Native(NativeFn::new(name, read_edn_tagged)));
}

/// Data readers that mark every tag for `core.clj`.
struct TagMarkers;

impl DataReaders for TagMarkers {
    fn read_tag(
        &mut self,
        tag: &Name,
        value: SForm,
        span: Span,
    ) -> Option<Result<SForm, Diagnostic>> {
        let node = |form: Form| Spanned::new(form, span);
        let head = node(Form::Symbol(Name::qualified("clojure.core", TAG_MARKER)));
        let tag = node(Form::Symbol(tag.clone()));
        Some(Ok(node(Form::List(vec![head, tag, value]))))
    }

    fn reads_every_tag(&self) -> bool {
        true
    }
}

/// `(__cljn-read-edn-tagged s)`: `[v]` for the first form `v` of `s`, its
/// tags marked, `[nil]` for a text without a form, or nil for a text the
/// reader rejects, which `core.clj` throws as `{:kind :invalid-input}`.
///
/// # Errors
///
/// Fails for a non-string argument.
fn read_edn_tagged(args: &[Value]) -> Result<Value, String> {
    let [Value::Str(text)] = args else {
        return Err("__cljn-read-edn-tagged requer uma string".to_string());
    };
    let mut markers = TagMarkers;
    let mut reader = FormReader::new(0, text).with_data_readers(&mut markers);
    Ok(match reader.read_one() {
        Ok(form) => {
            let value = form.as_ref().map_or(Value::Nil, form_to_value);
            Value::Vector(PVec::from(vec![value]))
        }
        Err(_) => Value::Nil,
    })
}

/// The syntax a form is read in from a native reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Syntax {
    /// The Clojure syntax of `read`, as `read-string` reads it.
    Clojure,
    /// EDN with every tag marked, as `__cljn-read-edn-tagged` reads it.
    TaggedEdn,
}

/// The form of `text` that starts at byte `position` and the byte position
/// just after it, or `None` when the reader rejects it or the text has no
/// form left, which the runtime's `rs_read_from` throws as
/// `{:kind :invalid-input}`.
pub(crate) fn read_form_at(text: &str, position: usize, syntax: Syntax) -> Option<(Value, usize)> {
    let rest = text.get(position..)?;
    let mut markers = TagMarkers;
    let mut reader = FormReader::new(0, rest);
    if syntax == Syntax::TaggedEdn {
        reader = reader.with_data_readers(&mut markers);
    }
    let form = reader.read_one().ok()??;
    let end = usize::try_from(reader.offset()).ok()?;
    Some((form_to_value(&form), position + end))
}

/// The byte position of the first character at or after `position` of
/// `text` that is not whitespace, a comma or in a `;` comment, as the
/// runtime's `rs_ws` skips before `reader-eof?` answers.
pub(crate) fn skip_separators(text: &str, position: usize) -> usize {
    let mut at = position.min(text.len());
    loop {
        let rest = text.get(at..).unwrap_or("");
        let trimmed = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        at += rest.len() - trimmed.len();
        if !trimmed.starts_with(';') {
            return at;
        }
        at += trimmed.find('\n').map_or(trimmed.len(), |end| end + 1);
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

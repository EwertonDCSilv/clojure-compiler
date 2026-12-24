//! Data readers of `clojure-native run` (#1246).
//!
//! An embedder that declares the `data_readers` mappings of its source roots
//! with [`Interp::declare_data_readers`] makes [`Interp::eval_file`] call a
//! tag's Var while the file is read, as Clojure's reader does: the result
//! replaces the literal before `quote`, syntax quote and the enclosing
//! collections see it. The JVM reads a top-level form only after the forms
//! before it ran, so a tag may use a Var that the file's own `ns` form
//! requires. The source reader reads a whole file at once, so the file is
//! read first with every registered tag kept in place, which records the
//! spans of the tags, and each top-level form holding one is read again
//! just before it runs, calling the Vars of the tags inside it.
//!
//! A tag whose Var is not defined when its form runs, a failing data reader
//! and a nil or non-form result are E0047, as in the build (#753).

use crate::{EvalError, Interp};
use clojure_diagnostics::Diagnostic;
use clojure_reader::{DataReaders, Resolver};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;
use std::rc::Rc;

/// Data reader Vars by the printed name of their tag, such as `app/id`.
pub type DataReaderVars = HashMap<String, Name>;

/// The forms of one source file, read with its tags kept in place, and the
/// spans of those tags.
pub(crate) struct FileForms {
    /// The top-level forms, prefix lists flattened.
    pub(crate) forms: Vec<SForm>,
    /// The spans of the registered tagged literals, in reading order.
    tagged: Vec<Span>,
}

/// Data readers that keep a registered tag's value in place and record its
/// span; another tag stays unknown (E0034).
struct Probe<'r> {
    readers: &'r DataReaderVars,
    tagged: Vec<Span>,
}

impl DataReaders for Probe<'_> {
    fn read_tag(
        &mut self,
        tag: &Name,
        value: SForm,
        span: Span,
    ) -> Option<Result<SForm, Diagnostic>> {
        self.readers.get(&tag.to_string())?;
        self.tagged.push(span);
        Some(Ok(value))
    }
}

/// Data readers that call the Var of each registered tag inside `within`
/// and keep the value of the others in place.
struct Caller<'i> {
    interp: &'i mut Interp,
    readers: Rc<DataReaderVars>,
    within: Span,
}

impl DataReaders for Caller<'_> {
    fn read_tag(
        &mut self,
        tag: &Name,
        value: SForm,
        span: Span,
    ) -> Option<Result<SForm, Diagnostic>> {
        let var = self.readers.get(&tag.to_string())?;
        if !encloses(self.within, span) {
            return Some(Ok(value));
        }
        Some(self.interp.call_data_reader(var, &value, span))
    }
}

/// Whether `outer` contains `inner`.
fn encloses(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

impl Interp {
    /// Makes [`Interp::eval_file`] call the data reader Var of each tag of
    /// `readers` while it reads a file, as `clojure-native run` reads the
    /// `data_readers` files of its source roots.
    pub fn declare_data_readers(&mut self, readers: DataReaderVars) {
        self.loader.data_readers = Rc::new(readers);
    }

    /// The forms of `text`, the source `name`, read from `resolver`, with
    /// the registered tags kept in place and their spans recorded.
    ///
    /// # Errors
    ///
    /// Returns the first read error, prefixed by `name`.
    pub(crate) fn read_file_forms(
        &self,
        name: &str,
        text: &str,
        resolver: &Resolver,
    ) -> Result<FileForms, EvalError> {
        let mut probe = Probe {
            readers: &self.loader.data_readers,
            tagged: Vec::new(),
        };
        let forms = read_flattened(name, text, resolver, &mut probe)?;
        Ok(FileForms {
            forms,
            tagged: probe.tagged,
        })
    }

    /// Form `index` of `file`, read again from `text` with its data readers
    /// called when it holds a registered tag, else as it was read.
    ///
    /// # Errors
    ///
    /// Returns the read error of the form, or the E0047 of a data reader.
    pub(crate) fn resolved_form(
        &mut self,
        file: &FileForms,
        index: usize,
        source: (&str, &str, &Resolver),
    ) -> Result<SForm, EvalError> {
        let form = &file.forms[index];
        if !file.tagged.iter().any(|tag| encloses(form.span, *tag)) {
            return Ok(form.clone());
        }
        let (name, text, resolver) = source;
        let mut caller = Caller {
            readers: Rc::clone(&self.loader.data_readers),
            interp: self,
            within: form.span,
        };
        let mut forms = read_flattened(name, text, resolver, &mut caller)?;
        // INVARIANT: reading the same text again yields the same top-level
        // forms, so `index` is in range.
        Ok(forms.swap_remove(index))
    }

    /// The form that data reader `var` returns for `value`, spanning `span`.
    ///
    /// # Errors
    ///
    /// E0047 when `var` is not defined, its call fails, or it returns nil or
    /// a value that is not a form.
    fn call_data_reader(
        &mut self,
        var: &Name,
        value: &SForm,
        span: Span,
    ) -> Result<SForm, Diagnostic> {
        let symbol = Spanned::new(Form::Symbol(var.clone()), span);
        let function = self.eval_top(&symbol).map_err(|_| unbound(var, span))?;
        let result = self
            .invoke_pub(&function, vec![crate::form_to_value(value)])
            .map_err(|error| reader_error(var, &error.msg, span))?;
        if matches!(result, clojure_value::Value::Nil) {
            // LispReader takes a nil result for "no form" and fails.
            return Err(reader_error(var, "retornou nil, que não é uma forma", span));
        }
        self.form_of(&result, span).map_err(|control| {
            reader_error(
                var,
                &control.into_error(|| EvalError::new("recur inválido")).msg,
                span,
            )
        })
    }
}

/// The forms of `text` read with `readers`, prefix lists flattened.
///
/// # Errors
///
/// Returns the first read error, prefixed by `name`.
fn read_flattened(
    name: &str,
    text: &str,
    resolver: &Resolver,
    readers: &mut dyn DataReaders,
) -> Result<Vec<SForm>, EvalError> {
    let forms = clojure_reader::read_source_with(0, text, resolver, readers)
        .map_err(|diagnostics| crate::read_error(name, diagnostics))?;
    clojure_expand::prefix_lists::flatten(forms)
        .map_err(|diagnostic| crate::read_error(name, diagnostic.into()))
}

/// E0047 for a data reader Var that is not defined, as the JVM calls an
/// unbound Var.
fn unbound(var: &Name, span: Span) -> Diagnostic {
    let namespace = var.ns.as_deref().unwrap_or_default();
    Diagnostic::error(
        "E0047",
        format!("data reader #'{var} não está definido: o namespace {namespace} precisa ser carregado (require) antes do uso da tag"),
    )
    .with_span(span)
}

/// E0047 for data reader `var` failing with `message`.
fn reader_error(var: &Name, message: &str, span: Span) -> Diagnostic {
    Diagnostic::error("E0047", format!("erro no data reader #'{var}: {message}")).with_span(span)
}

#[cfg(test)]
#[path = "../tests/unit/data_readers/mod.rs"]
mod tests;

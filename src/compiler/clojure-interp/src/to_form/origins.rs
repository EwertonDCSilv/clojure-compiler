//! Source spans of the syntax a macro receives, recovered from its result (#1065).
//!
//! A macro usually returns pieces of its arguments unchanged: `deftest` places
//! the `(is ...)` forms of its body inside a `fn`. Those pieces are the same
//! reference-counted collections that [`Origins::value_of`] built from the
//! call's syntax, so [`super::value_to_form_from`] can give them back their
//! original spans by identity. A later macro call among them then reports its
//! own line in `(meta &form)`, as on the JVM, and diagnostics point at the
//! source rather than at the outer call.

use super::form_to_value;
use clojure_span::Span;
use clojure_syntax::{Form, SForm};
use clojure_value::Value;
use std::collections::HashMap;

/// The spans of the collection values converted from syntax, by identity.
///
/// INVARIANT: every recorded value stays alive in `kept` as long as the table,
/// so no recorded address can be reused by a value built later.
#[derive(Default)]
pub struct Origins {
    spans: HashMap<*const (), Span>,
    kept: Vec<Value>,
}

impl Origins {
    /// Converts `form` like [`form_to_value`] and records the span of each
    /// list, vector, map and set the result contains.
    pub fn value_of(&mut self, form: &SForm) -> Value {
        let value = form_to_value(form);
        self.record(form, &value);
        value
    }

    /// The recorded span of collection `value`, or `None` for any other value.
    pub fn span_of(&self, value: &Value) -> Option<Span> {
        identity(value).and_then(|key| self.spans.get(&key).copied())
    }

    /// Records `value`, converted from `form`, and its nested collections.
    fn record(&mut self, form: &SForm, value: &Value) {
        let Some(key) = identity(value) else {
            return;
        };
        self.spans.insert(key, form.span);
        self.kept.push(value.clone());
        match (&plain_form(form).node, value.unmeta()) {
            (Form::List(forms), Value::List(values)) => self.record_all(forms, values.iter()),
            (Form::Vector(forms), Value::Vector(values))
            | (Form::Set(forms), Value::Set(values)) => self.record_all(forms, values.iter()),
            (Form::Map(pairs), Value::Map(values)) => {
                for ((key_form, value_form), (key, value)) in pairs.iter().zip(values.iter()) {
                    self.record(key_form, key);
                    self.record(value_form, value);
                }
            }
            _ => {}
        }
    }

    /// Records each value of `values` against the form at the same position.
    fn record_all<'v>(&mut self, forms: &[SForm], values: impl Iterator<Item = &'v Value>) {
        for (form, value) in forms.iter().zip(values) {
            self.record(form, value);
        }
    }
}

/// The form inside any reader-metadata wrappers of `form`.
fn plain_form(form: &SForm) -> &SForm {
    match &form.node {
        Form::Meta { form, .. } => plain_form(form),
        _ => form,
    }
}

/// The address of the shared storage of collection `value`, ignoring metadata.
fn identity(value: &Value) -> Option<*const ()> {
    match value.unmeta() {
        Value::List(list) => Some(std::rc::Rc::as_ptr(list).cast()),
        Value::Vector(items) | Value::Set(items) => Some(std::rc::Rc::as_ptr(items).cast()),
        Value::Map(pairs) => Some(std::rc::Rc::as_ptr(pairs).cast()),
        _ => None,
    }
}

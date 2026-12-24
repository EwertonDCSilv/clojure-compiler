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
use clojure_value::{PMap, PSet, Value};
use std::collections::HashMap;

/// The spans of the collection values converted from syntax, by identity.
///
/// INVARIANT: every recorded value stays alive in `kept` as long as the table,
/// so no recorded address can be reused by a value built later.
#[derive(Default)]
pub struct Origins {
    spans: HashMap<(usize, usize), Span>,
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
            (Form::Vector(forms), Value::Vector(values)) => self.record_all(forms, values.iter()),
            (Form::Set(forms), Value::Set(values)) => self.record_members(forms, values),
            (Form::Map(pairs), Value::Map(values)) => self.record_entries(pairs, values),
            _ => {}
        }
    }

    /// Records each member of `values` against the form it was converted
    /// from, found by value, as a hash set iterates in hash order.
    fn record_members(&mut self, forms: &[SForm], values: &PSet) {
        for form in forms {
            if let Some(member) = values.get(&form_to_value(form)) {
                self.record(form, member);
            }
        }
    }

    /// Records each key and value of `values` against the forms they were
    /// converted from, found by key, as a hash map iterates in hash order.
    fn record_entries(&mut self, pairs: &[(SForm, SForm)], values: &PMap) {
        for (key_form, value_form) in pairs {
            if let Some((key, value)) = values.entry(&form_to_value(key_form)) {
                self.record(key_form, key);
                self.record(value_form, value);
            }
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

/// The addresses of the shared storage of collection `value`, ignoring
/// metadata; `None` for an empty hash set or map, which owns no storage and
/// so has no identity.
fn identity(value: &Value) -> Option<(usize, usize)> {
    let key = match value.unmeta() {
        Value::List(list) => Some((std::rc::Rc::as_ptr(list) as usize, 0)),
        Value::Vector(items) => Some(items.identity()),
        Value::Set(items) => Some(items.identity()),
        Value::Map(pairs) => Some(pairs.identity()),
        _ => None,
    };
    key.filter(|&key| key != (0, 0))
}

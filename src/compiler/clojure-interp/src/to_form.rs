//! Conversion between source forms and bootstrap values.
//!
//! [`form_to_value`] turns quoted syntax and macro arguments into data.
//! Build-time macro expansion (ADR-0004) evaluates a macro in this interpreter
//! and hands its result to the compiled pipeline as syntax. [`value_to_form`] is
//! the inverse of [`form_to_value`] for data: every generated form gets
//! the span of the macro call, because bootstrap values carry no source
//! positions. Functions have no source representation and are rejected.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use clojure_value::{List, Value};
use std::rc::Rc;

/// Converts `value` and every nested element into a form spanning `span`.
///
/// Maps and sets keep their insertion order; symbols and keywords keep their
/// namespace; regex values keep their opaque pattern.
///
/// # Errors
///
/// Returns a user-facing message naming the value type when `value` contains an
/// interpreted or native function.
pub fn value_to_form(value: &Value, span: Span) -> Result<SForm, String> {
    let node = match value {
        Value::Nil => Form::Nil,
        Value::Bool(b) => Form::Bool(*b),
        Value::Int(n) => Form::Int(*n),
        Value::Float(x) => Form::Float(*x),
        Value::Char(c) => Form::Char(*c),
        Value::Str(s) => Form::Str(s.to_string()),
        Value::Regex(pattern) => Form::Regex(pattern.clone()),
        Value::Symbol(name) => Form::Symbol(name.as_ref().clone()),
        Value::Keyword(name) => Form::Keyword(name.as_ref().clone()),
        Value::List(list) => Form::List(all_to_forms(list.iter(), span)?),
        Value::Vector(items) => Form::Vector(all_to_forms(items.iter(), span)?),
        Value::Set(items) => Form::Set(all_to_forms(items.iter(), span)?),
        Value::Map(pairs) => Form::Map(
            pairs
                .iter()
                .map(|(k, v)| Ok((value_to_form(k, span)?, value_to_form(v, span)?)))
                .collect::<Result<_, String>>()?,
        ),
        Value::Fn(_) | Value::Native(_) => {
            return Err(format!(
                "valor do tipo {} (função) não tem representação como forma",
                value.type_name()
            ))
        }
    };
    Ok(Spanned::new(node, span))
}

/// Converts each value of a sequence, stopping at the first error.
fn all_to_forms<'v>(
    values: impl Iterator<Item = &'v Value>,
    span: Span,
) -> Result<Vec<SForm>, String> {
    values.map(|value| value_to_form(value, span)).collect()
}

/// Converts source syntax to bootstrap data for `quote`.
///
/// Metadata wrappers are intentionally stripped because bootstrap values do not
/// carry metadata.
pub fn form_to_value(f: &SForm) -> Value {
    match f.node.strip_meta() {
        Form::Nil => Value::Nil,
        Form::Bool(b) => Value::Bool(*b),
        Form::Int(n) => Value::Int(*n),
        Form::Float(x) => Value::Float(*x),
        Form::Char(c) => Value::Char(*c),
        Form::Str(s) => Value::str(s.as_str()),
        Form::Regex(pattern) => Value::Regex(pattern.clone()),
        Form::Symbol(n) => Value::symbol(n.clone()),
        Form::Keyword(n) => Value::keyword(n.clone()),
        Form::List(items) => Value::List(List::from_vec(items.iter().map(form_to_value).collect())),
        Form::Vector(items) => Value::Vector(Rc::new(items.iter().map(form_to_value).collect())),
        Form::Set(items) => Value::Set(Rc::new(items.iter().map(form_to_value).collect())),
        Form::Map(pairs) => Value::Map(Rc::new(
            pairs
                .iter()
                .map(|(k, v)| (form_to_value(k), form_to_value(v)))
                .collect(),
        )),
        Form::Meta { .. } => unreachable!("strip_meta remove Meta"),
    }
}

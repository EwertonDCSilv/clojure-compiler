//! Conversion of bootstrap values back to source forms.
//!
//! Build-time macro expansion (ADR-0004) evaluates a macro in this interpreter
//! and hands its result to the compiled pipeline as syntax. [`value_to_form`] is
//! the inverse of [`crate::form_to_value`] for data: every generated form gets
//! the span of the macro call, because bootstrap values carry no source
//! positions. Functions have no source representation and are rejected.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use clojure_value::Value;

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

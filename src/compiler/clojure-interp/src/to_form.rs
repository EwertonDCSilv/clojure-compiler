//! Conversion between source forms and bootstrap values.
//!
//! [`form_to_value`] turns quoted syntax and macro arguments into data.
//! Build-time macro expansion (ADR-0004) evaluates a macro in this interpreter
//! and hands its result to the compiled pipeline as syntax. [`value_to_form`] is
//! the inverse of [`form_to_value`] for data: a generated form gets the span
//! of the macro call, because bootstrap values carry no source positions,
//! while [`value_to_form_from`] gives the collections a macro received back
//! their own spans through [`Origins`]. Metadata becomes a `^` wrapper again (#994); functions and atoms
//! have no source representation and are rejected. Quoted data that holds a
//! Var is rebuilt by an expression, so the program reads the Var (#1287). A BigInt literal within the
//! 128-bit range becomes a [`Value::BigInt`] and back (#995); ratio and
//! BigDecimal literals stay the reader's constructor calls. Source text holds
//! no lone surrogate half, so a string or char that holds one (#1283) becomes
//! its output text, the half as `?`.

use clojure_span::{Span, Spanned};
use clojure_syntax::{big_number_form, BigNumber, BigNumberKind, Form, Name, SForm};
use clojure_value::{List, Value};

mod origins;
mod quoted_vars;
pub use origins::Origins;

/// Converts `value` and every nested element into a form spanning `span`.
///
/// Maps and sets keep their iteration order; symbols and keywords keep their
/// namespace; regex values keep their opaque pattern.
///
/// # Errors
///
/// Returns a user-facing message naming the value type when `value` contains an
/// interpreted or native function.
pub fn value_to_form(value: &Value, span: Span) -> Result<SForm, String> {
    value_to_form_from(value, span, &Origins::default())
}

/// Converts `value` like [`value_to_form`], except that a collection recorded
/// in `origins` keeps its recorded span, and the values inside it default to
/// that span instead of `span`.
///
/// # Errors
///
/// As [`value_to_form`].
pub fn value_to_form_from(value: &Value, span: Span, origins: &Origins) -> Result<SForm, String> {
    let span = origins.span_of(value).unwrap_or(span);
    let to_form = |value: &Value| value_to_form_from(value, span, origins);
    let node = match value {
        Value::Nil => Form::Nil,
        Value::Bool(b) => Form::Bool(*b),
        Value::Int(n) => Form::Int(*n),
        Value::BigInt(n) => big_number_form(BigNumberKind::BigInt, &[&n.to_string()], span).node,
        Value::Float(x) => Form::Float(*x),
        Value::Char(c) => Form::Char(clojure_value::utf16::escaped_unit(*c).map_or(*c, |_| '?')),
        Value::Str(s) => Form::Str(crate::output::encoded(s.to_string())),
        Value::Regex(pattern) => Form::Regex(pattern.clone()),
        Value::Symbol(name) => Form::Symbol(name.as_ref().clone()),
        Value::Keyword(name) => Form::Keyword(name.as_ref().clone()),
        Value::List(list) => match quoted_vars::quoted_var_data(list) {
            Some(data) => return quoted_vars::constructor(data, span, &to_form),
            None => Form::List(list.iter().map(to_form).collect::<Result<_, _>>()?),
        },
        Value::Vector(items) => Form::Vector(items.iter().map(to_form).collect::<Result<_, _>>()?),
        Value::Set(items) => Form::Set(items.iter().map(to_form).collect::<Result<_, _>>()?),
        Value::Map(pairs) => Form::Map(
            pairs
                .iter()
                .map(|(k, v)| Ok((to_form(k)?, to_form(v)?)))
                .collect::<Result<_, String>>()?,
        ),
        Value::Meta(annotated) => Form::Meta {
            meta: Box::new(to_form(&annotated.meta)?),
            form: Box::new(to_form(&annotated.value)?),
        },
        Value::Fn(_) | Value::Native(_) => {
            return Err(format!(
                "valor do tipo {} (função) não tem representação como forma",
                value.type_name()
            ))
        }
        Value::LazySeq(_) | Value::Cons(_) => match clojure_value::realized_items(value) {
            Some(items) => Form::List(items.iter().map(to_form).collect::<Result<_, _>>()?),
            None => {
                return Err(
                    "uma seq preguiçosa não realizada não tem representação como forma".to_string(),
                )
            }
        },
        Value::Atom(_) => return Err("um atom não tem representação como forma".to_string()),
        Value::Host(_) => {
            return Err("um objeto de host não tem representação como forma".to_string())
        }
        Value::Exception(_) => {
            return Err("uma exceção não tem representação como forma".to_string())
        }
        // A Var spliced into an expansion stands for itself, as `(var ns/name)`.
        Value::Var(var) => Form::List(vec![
            Spanned::new(Form::sym("var"), span),
            Spanned::new(
                Form::Symbol(Name::qualified(&*var.namespace.name, &*var.name)),
                span,
            ),
        ]),
        Value::Namespace(_) => {
            return Err("um namespace não tem representação como forma".to_string())
        }
        Value::Writer(_) => return Err("um writer não tem representação como forma".to_string()),
        Value::Delay(_) => return Err("um delay não tem representação como forma".to_string()),
    };
    Ok(Spanned::new(node, span))
}

/// Converts source syntax to bootstrap data for `quote` and macro arguments.
///
/// A symbol or collection keeps its reader metadata (#994): `^:k` becomes
/// `{:k true}` and `^Tag` becomes `{:tag Tag}`. Other values drop it.
pub fn form_to_value(f: &SForm) -> Value {
    let Form::Meta { meta, form } = &f.node else {
        return plain_value(&f.node);
    };
    let value = form_to_value(form);
    value.with_meta(reader_meta(meta)).unwrap_or(value)
}

/// The metadata map that reader metadata `meta` denotes.
pub(crate) fn reader_meta(meta: &SForm) -> Value {
    let entry = |key: &str, value: Value| {
        Value::Map(clojure_value::PMap::from_pairs(vec![(
            Value::keyword(Name::simple(key)),
            value,
        )]))
    };
    match meta.node.strip_meta() {
        Form::Keyword(name) => Value::Map(clojure_value::PMap::from_pairs(vec![(
            Value::keyword(name.clone()),
            Value::Bool(true),
        )])),
        Form::Symbol(_) | Form::Str(_) => entry("tag", form_to_value(meta)),
        _ => form_to_value(meta),
    }
}

/// The value of form `node` without metadata of its own.
fn plain_value(node: &Form) -> Value {
    if let Some(n) = bigint_literal(node) {
        return Value::BigInt(n);
    }
    match node {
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
        Form::Vector(items) => Value::Vector(
            items
                .iter()
                .map(form_to_value)
                .collect::<clojure_value::PVec>(),
        ),
        Form::Set(items) => Value::Set(clojure_value::PSet::from(
            crate::primitives::in_hash_order(items.iter().map(form_to_value).collect()),
        )),
        Form::Map(pairs) => Value::Map(clojure_value::PMap::from_pairs(
            pairs
                .iter()
                .map(|(k, v)| (form_to_value(k), form_to_value(v)))
                .collect(),
        )),
        Form::Meta { form, .. } => form_to_value(form),
    }
}

/// The value of `node` when it is a BigInt literal within the 128-bit range.
fn bigint_literal(node: &Form) -> Option<i128> {
    let literal = BigNumber::of(node)?;
    (literal.kind == BigNumberKind::BigInt)
        .then(|| literal.text.parse().ok())
        .flatten()
}

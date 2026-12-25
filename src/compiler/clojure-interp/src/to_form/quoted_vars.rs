//! Vars inside the quoted data of a macro expansion (#1287).
//!
//! A macro may return `(quote data)` whose data holds a Var object, as
//! `(list 'quote [(var x)])` does. The JVM embeds the Var as a constant, so
//! the program reads the Var itself. Source syntax has no Var literal: a Var
//! becomes the form `(var ns/name)`, which inside `quote` would stay a list.
//! Such a quotation is therefore rewritten as an expression that builds the
//! same data: each symbol is quoted, a list becomes a `clojure.core/list`
//! call, vectors, maps and sets stay literals, which evaluate their items,
//! metadata becomes `with-meta`, and each Var evaluates to itself. Data
//! without a Var keeps its `quote`.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{List, Value};

/// The data of `list` when it is `(quote data)` and `data` holds a Var.
pub(super) fn quoted_var_data(list: &List) -> Option<&Value> {
    let mut items = list.iter();
    let (Some(Value::Symbol(head)), Some(data), None) = (items.next(), items.next(), items.next())
    else {
        return None;
    };
    let is_quote =
        head.name == "quote" && matches!(head.ns.as_deref(), None | Some("clojure.core"));
    (is_quote && holds_var(data)).then_some(data)
}

/// Whether `value` is a Var or a collection that holds one.
fn holds_var(value: &Value) -> bool {
    match value {
        Value::Var(_) => true,
        Value::List(items) => items.iter().any(holds_var),
        Value::Vector(items) => items.iter().any(holds_var),
        Value::Set(items) => items.iter().any(holds_var),
        Value::Map(pairs) => pairs.iter().any(|(k, v)| holds_var(k) || holds_var(v)),
        Value::Meta(annotated) => holds_var(&annotated.value),
        _ => false,
    }
}

/// The expression that builds `data` with its Vars, as the module explains;
/// `to_form` converts a value that needs no rewriting.
///
/// # Errors
///
/// Returns the message of a value without a form, from `to_form`.
pub(super) fn constructor(
    data: &Value,
    span: Span,
    to_form: &dyn Fn(&Value) -> Result<SForm, String>,
) -> Result<SForm, String> {
    let build = |value: &Value| constructor(value, span, to_form);
    let node = match data {
        Value::Symbol(_) => call(Form::sym("quote"), vec![to_form(data)?], span),
        Value::List(items) => {
            let items = items.iter().map(build).collect::<Result<_, _>>()?;
            call(
                Form::Symbol(Name::qualified("clojure.core", "list")),
                items,
                span,
            )
        }
        Value::Vector(items) => Form::Vector(items.iter().map(build).collect::<Result<_, _>>()?),
        Value::Set(items) => Form::Set(items.iter().map(build).collect::<Result<_, _>>()?),
        Value::Map(pairs) => Form::Map(
            pairs
                .iter()
                .map(|(k, v)| Ok((build(k)?, build(v)?)))
                .collect::<Result<_, String>>()?,
        ),
        Value::Meta(annotated) => {
            let meta = call(Form::sym("quote"), vec![to_form(&annotated.meta)?], span);
            let args = vec![build(&annotated.value)?, Spanned::new(meta, span)];
            call(
                Form::Symbol(Name::qualified("clojure.core", "with-meta")),
                args,
                span,
            )
        }
        _ => return to_form(data),
    };
    Ok(Spanned::new(node, span))
}

/// The call form `(head args...)`.
fn call(head: Form, args: Vec<SForm>, span: Span) -> Form {
    Form::List(
        std::iter::once(Spanned::new(head, span))
            .chain(args)
            .collect(),
    )
}

#[cfg(test)]
#[path = "../../tests/unit/quoted_vars/mod.rs"]
mod tests;

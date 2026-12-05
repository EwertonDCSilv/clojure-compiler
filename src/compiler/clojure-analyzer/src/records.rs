//! Inline protocol implementations of `defrecord` (issue #303).
//!
//! `(defrecord Name [fields] Proto (method [this args] body) ...)` becomes the plain
//! `(defrecord Name [fields])` followed by `(extend-type Name Proto (method ...) ...)`,
//! the form native dispatch already registers. Inside each method the record's
//! fields are bound by name, as on the JVM, and then the method's own parameters,
//! so parameters shadow fields. Parameters are renamed to fresh locals first, so a
//! parameter pattern such as `_` still works.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// `forms` with every `defrecord` carrying inline implementations split in two.
pub(crate) fn split_inline_impls(forms: &[SForm]) -> Vec<SForm> {
    let mut out = Vec::with_capacity(forms.len());
    for form in forms {
        match split(form) {
            Some((record, extension)) => out.extend([record, extension]),
            None => out.push(form.clone()),
        }
    }
    out
}

/// The plain record and its `extend-type`, or `None` for other forms.
fn split(form: &SForm) -> Option<(SForm, SForm)> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let head = items.first()?;
    if !matches!(head.node.strip_meta(), Form::Symbol(n) if n.name == "defrecord")
        || items.len() <= 3
    {
        return None;
    }
    let (name, fields) = (&items[1], &items[2]);
    let Form::Vector(field_names) = fields.node.strip_meta() else {
        return None;
    };
    let span = form.span;
    let mut extension = vec![sym("extend-type", span), name.clone()];
    for item in &items[3..] {
        match item.node.strip_meta() {
            Form::List(method) => extension.push(method_with_fields(method, field_names, span)?),
            _ => extension.push(item.clone()),
        }
    }
    let record = Spanned::new(Form::List(items[..3].to_vec()), span);
    Some((record, Spanned::new(Form::List(extension), span)))
}

fn sym(text: &str, span: Span) -> SForm {
    Spanned::new(Form::sym(text), span)
}

/// `(m [this args] body)` → `(m [p0 p1] (let [field (get p0 :field) ... this p0 args p1] body))`.
fn method_with_fields(method: &[SForm], fields: &[SForm], span: Span) -> Option<SForm> {
    let (name, rest) = method.split_first()?;
    let (params, body) = rest.split_first()?;
    let Form::Vector(params) = params.node.strip_meta() else {
        return None;
    };
    params.first()?;
    let fresh: Vec<SForm> = (0..params.len())
        .map(|i| sym(&format!("__cljn_rec_p{i}"), span))
        .collect();
    let mut bindings = Vec::new();
    for field in fields {
        let Form::Symbol(field_name) = field.node.strip_meta() else {
            return None;
        };
        let key = Spanned::new(Form::Keyword(Name::simple(field_name.name.clone())), span);
        let get = Spanned::new(Form::Symbol(Name::qualified("clojure.core", "get")), span);
        let read = Spanned::new(Form::List(vec![get, fresh[0].clone(), key]), span);
        bindings.extend([field.clone(), read]);
    }
    for (param, local) in params.iter().zip(&fresh) {
        bindings.extend([param.clone(), local.clone()]);
    }
    let mut let_form = vec![sym("let", span), Spanned::new(Form::Vector(bindings), span)];
    let_form.extend(body.iter().cloned());
    Some(Spanned::new(
        Form::List(vec![
            name.clone(),
            Spanned::new(Form::Vector(fresh), span),
            Spanned::new(Form::List(let_form), span),
        ]),
        span,
    ))
}

#[cfg(test)]
#[path = "../tests/unit/records/mod.rs"]
mod tests;

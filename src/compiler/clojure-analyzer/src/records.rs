//! Inline protocol implementations of `defrecord` (issue #303).
//!
//! `(defrecord Name [fields] Proto (method [this args] body) ...)` becomes the plain
//! `(defrecord Name [fields])` followed by `(extend-type Name Proto (method ...) ...)`,
//! the form native dispatch already registers. Inside each method the record's
//! fields are bound by name, as on the JVM, and then the method's own parameters,
//! so parameters shadow fields. Parameters are renamed to fresh locals first, so a
//! parameter pattern such as `_` still works.
//!
//! A `defrecord` whose map factory the program mentions also gets it (issue #313):
//! `(map->Name m)` builds the record from the field values of `m`, absent fields
//! being `nil`, then associates every entry of `m`, so extra keys are kept as on
//! the JVM. Unreferenced factories are not generated, so programs that do not use
//! them compile exactly as before.

mod object_methods;

pub(crate) use object_methods::TO_STRING_METHOD;

use crate::core_names::core_symbol;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashSet;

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

/// `forms` with a `map->Name` factory `defn` after every `(defrecord Name [fields])`
/// whose factory some form mentions, qualified or not.
///
/// Must run after [`split_inline_impls`], which leaves only plain records.
pub(crate) fn with_map_factories(forms: Vec<SForm>) -> Vec<SForm> {
    let mut used = HashSet::new();
    forms
        .iter()
        .for_each(|form| collect_factory_names(form, &mut used));
    let mut out = Vec::with_capacity(forms.len());
    for form in forms {
        let factory = crate::top_level::match_defrecord(&form)
            .filter(|(name, _)| used.contains(&format!("map->{name}")))
            .map(|(name, fields)| map_factory(&name, &fields, form.span));
        out.push(form);
        out.extend(factory);
    }
    out
}

/// Adds to `used` the name of every `map->...` symbol in `form`, ignoring its namespace.
fn collect_factory_names(form: &SForm, used: &mut HashSet<String>) {
    match form.node.strip_meta() {
        Form::Symbol(n) if n.name.starts_with("map->") => {
            used.insert(n.name.clone());
        }
        Form::List(items) | Form::Vector(items) | Form::Set(items) => {
            items
                .iter()
                .for_each(|item| collect_factory_names(item, used));
        }
        Form::Map(pairs) => pairs.iter().for_each(|(k, v)| {
            collect_factory_names(k, used);
            collect_factory_names(v, used);
        }),
        _ => {}
    }
}

/// `(defn map->Name [m] (reduce-kv (fn [r k v] (assoc r k v)) (->Name (get m :f) ...) m))`.
fn map_factory(name: &str, fields: &[String], span: Span) -> SForm {
    let list = |items: Vec<SForm>| Spanned::new(Form::List(items), span);
    let vector = |items: Vec<SForm>| Spanned::new(Form::Vector(items), span);
    let core = |name: &str| Spanned::new(Form::Symbol(Name::qualified("clojure.core", name)), span);
    let mut construct = vec![sym(&format!("->{name}"), span)];
    construct.extend(fields.iter().map(|field| {
        let key = Spanned::new(Form::Keyword(Name::simple(field.clone())), span);
        list(vec![core("get"), sym("m", span), key])
    }));
    let [r, k, v] = ["r", "k", "v"].map(|local| sym(local, span));
    let assoc = list(vec![core("assoc"), r.clone(), k.clone(), v.clone()]);
    let step = list(vec![core_symbol("fn", span), vector(vec![r, k, v]), assoc]);
    let body = list(vec![
        core("reduce-kv"),
        step,
        list(construct),
        sym("m", span),
    ]);
    list(vec![
        sym("defn", span),
        sym(&format!("map->{name}"), span),
        vector(vec![sym("m", span)]),
        body,
    ])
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
    extension.extend(inline_methods(&items[3..], field_names, span)?);
    let record = Spanned::new(Form::List(items[..3].to_vec()), span);
    Some((record, Spanned::new(Form::List(extension), span)))
}

/// Binds record fields for each inline method, handling Object overrides separately.
fn inline_methods(items: &[SForm], fields: &[SForm], span: Span) -> Option<Vec<SForm>> {
    let mut object_section = false;
    let mut lowered = Vec::with_capacity(items.len());
    for item in items {
        match item.node.strip_meta() {
            Form::Symbol(name) => {
                object_section = object_methods::is_object_section(name);
                lowered.push(item.clone());
            }
            Form::List(method) => {
                let normalized;
                let method = if object_section {
                    normalized = object_methods::normalize(method)?;
                    normalized.as_slice()
                } else {
                    method
                };
                lowered.push(method_with_fields(method, fields, span, &record_field)?);
            }
            _ => lowered.push(item.clone()),
        }
    }
    Some(lowered)
}

/// Unqualified symbol at `span`.
fn sym(text: &str, span: Span) -> SForm {
    Spanned::new(Form::sym(text), span)
}

/// Reads record field `name` of `this` as `(clojure.core/get this :name)`.
fn record_field(_index: usize, name: &Name, this: &SForm, span: Span) -> SForm {
    let key = Spanned::new(Form::Keyword(Name::simple(name.name.clone())), span);
    let get = Spanned::new(Form::Symbol(Name::qualified("clojure.core", "get")), span);
    Spanned::new(Form::List(vec![get, this.clone(), key]), span)
}

/// Builds the read of field `index`, named `name`, of the object `this`.
pub(crate) type FieldReader = dyn Fn(usize, &Name, &SForm, Span) -> SForm;

/// `(m [this args] body)` → `(m [p0 p1] (let [field (read p0) ... this p0 args p1]
/// body))`, where `read` builds each field read.
pub(crate) fn method_with_fields(
    method: &[SForm],
    fields: &[SForm],
    span: Span,
    read: &FieldReader,
) -> Option<SForm> {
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
    for (index, field) in fields.iter().enumerate() {
        let Form::Symbol(field_name) = field.node.strip_meta() else {
            return None;
        };
        bindings.extend([field.clone(), read(index, field_name, &fresh[0], span)]);
    }
    for (param, local) in params.iter().zip(&fresh) {
        bindings.extend([param.clone(), local.clone()]);
    }
    let mut let_form = vec![
        core_symbol("let", span),
        Spanned::new(Form::Vector(bindings), span),
    ];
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

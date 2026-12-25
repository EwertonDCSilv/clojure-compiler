//! Forward declarations, `(def ^{:declared true} name)`, the forms that
//! `declare` writes (#1232, #1298).
//!
//! The analyzer resolves a top-level name defined later in its namespace, and
//! a primitive before a Var, so a declaration of a defined name interns
//! nothing natively and is dropped: the Var is the one its definition gives,
//! and a declared primitive name stays the primitive. A declaration of a name
//! that no other top-level form of its namespace or of `clojure.core` defines
//! stays a root-free `def`, which interns an unbound Var as on the JVM, so
//! `#'name`, `bound?` and `.isBound` see it.
//!
//! Runs after the core macros expand, so `declare` is already a `do` of
//! declarations spliced at top level.

use crate::top_level::form_ns;
use clojure_expand::{names_form, CORE_NS};
use clojure_syntax::{Form, SForm};
use std::collections::HashSet;

/// A namespace and an unqualified name it defines.
type Defined = HashSet<(String, String)>;

/// `forms` without the forward declarations of a primitive or of a name that
/// another top-level form of its namespace or of `clojure.core` defines.
pub(crate) fn resolve(forms: Vec<SForm>) -> Vec<SForm> {
    let defined = defined_names(&forms);
    let mut ns = String::from("user");
    forms
        .into_iter()
        .filter(|form| {
            if let Some(name) = form_ns(form) {
                ns = name;
            }
            forward_declaration(form).is_none_or(|name| interns_var(&defined, &ns, name))
        })
        .collect()
}

/// Whether a declaration of `name` in `ns` interns its own Var.
fn interns_var(defined: &Defined, ns: &str, name: &str) -> bool {
    let is_defined = |ns: &str| defined.contains(&(ns.to_owned(), name.to_owned()));
    !crate::is_primitive(name) && !is_defined(ns) && !is_defined(CORE_NS)
}

/// The names each namespace of `forms` defines with a top-level form other
/// than a forward declaration.
fn defined_names(forms: &[SForm]) -> Defined {
    let mut defined = Defined::new();
    let mut ns = String::from("user");
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
            continue;
        }
        if forward_declaration(form).is_some() {
            continue;
        }
        defined.extend(definition_names(form).into_iter().map(|n| (ns.clone(), n)));
    }
    defined
}

/// The names top-level `form` defines: the name of a `def...` form, the
/// constructors of a `defrecord` or `deftype`, and the methods of a
/// `defprotocol`.
fn definition_names(form: &SForm) -> Vec<String> {
    let Form::List(items) = form.node.strip_meta() else {
        return Vec::new();
    };
    let [head, name, rest @ ..] = items.as_slice() else {
        return Vec::new();
    };
    let (Form::Symbol(head), Form::Symbol(name)) = (head.node.strip_meta(), name.node.strip_meta())
    else {
        return Vec::new();
    };
    if !head.name.starts_with("def") || name.ns.is_some() {
        return Vec::new();
    }
    let name = name.name.clone();
    match head.name.as_str() {
        "defrecord" => vec![format!("->{name}"), format!("map->{name}"), name],
        "deftype" => vec![format!("->{name}"), name],
        "defprotocol" => std::iter::once(name)
            .chain(protocol_methods(rest))
            .collect(),
        _ => vec![name],
    }
}

/// The method names of the `defprotocol` body `body`.
fn protocol_methods(body: &[SForm]) -> impl Iterator<Item = String> + '_ {
    body.iter().filter_map(|item| match item.node.strip_meta() {
        Form::List(signature) => match signature.first()?.node.strip_meta() {
            Form::Symbol(method) if method.ns.is_none() => Some(method.name.clone()),
            _ => None,
        },
        _ => None,
    })
}

/// The declared name when `form` is `(def ^{:declared true} name)`.
fn forward_declaration(form: &SForm) -> Option<&str> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, name] = items.as_slice() else {
        return None;
    };
    if !matches!(head.node.strip_meta(), Form::Symbol(head) if names_form(head, "def")) {
        return None;
    }
    if !is_declared(&name.node) {
        return None;
    }
    match name.node.strip_meta() {
        Form::Symbol(symbol) if symbol.ns.is_none() => Some(&symbol.name),
        _ => None,
    }
}

/// Whether the metadata of `form` holds `:declared true`.
fn is_declared(form: &Form) -> bool {
    let Form::Meta { meta, form } = form else {
        return false;
    };
    let declared = |(key, value): &(SForm, SForm)| {
        matches!(&key.node, Form::Keyword(k) if k.ns.is_none() && k.name == "declared")
            && matches!(value.node, Form::Bool(true))
    };
    matches!(&meta.node, Form::Map(entries) if entries.iter().any(declared))
        || is_declared(&form.node)
}

#[cfg(test)]
#[path = "../tests/unit/forward_declarations/mod.rs"]
mod tests;

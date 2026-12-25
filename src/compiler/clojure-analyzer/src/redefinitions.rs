//! Top-level `defn`s that compile through their Var (#1275, #875).
//!
//! A `defn` compiles to one function symbol that calls reach directly. Two
//! kinds of `defn` need its Var instead:
//!
//! - a redefined name: on the JVM, a second top-level `def` or `defn` of a
//!   name replaces the Var's root, and every later call, from any function,
//!   sees the new value, where a symbol would be defined twice (#1275);
//! - a dynamic Var, `^:dynamic` or `^{:dynamic true}`, which `binding`
//!   rebinds for the calls of other functions (#875).
//!
//! [`lower`] makes every such `defn` a data `def` of a function,
//!
//! ```text
//! (defn f doc? attrs? [x] body)  =>  (def f (clojure.core/fn [x] body))
//! ```
//!
//! whose global slot each definition stores in source order, so calls go
//! through the Var as on the JVM. The name keeps its metadata, and `defn-`
//! marks it private. The `fn` is anonymous, so a recursive call also goes
//! through the Var. Any other `defn` keeps its direct function.

use crate::global_defs::match_def;
use crate::lexical_defn::defn_parts;
use crate::top_level::form_ns;
use clojure_expand::{names_form, CORE_NS};
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// `forms` with the `defn`s of every name defined more than once in its
/// namespace, and of every dynamic Var, rewritten as `def`s of functions.
pub(crate) fn lower(forms: &[SForm]) -> Vec<SForm> {
    let counts = definition_counts(forms);
    let dynamic = forms
        .iter()
        .any(|form| defn_parts(form).is_some_and(|(binding, _, _)| is_dynamic(binding)));
    if !dynamic && counts.values().all(|&count| count < 2) {
        return forms.to_vec();
    }
    let mut ns = String::from("user");
    forms
        .iter()
        .map(|form| {
            if let Some(name) = form_ns(form) {
                ns = name;
            }
            let redefined = |name: &str| counts.get(&(ns.clone(), name.to_string())) > Some(&1);
            match defn_parts(form) {
                Some((binding, name, _)) if is_dynamic(binding) || redefined(&name.name) => {
                    as_def(form).unwrap_or_else(|| form.clone())
                }
                _ => form.clone(),
            }
        })
        .collect()
}

/// Whether the metadata of name form `binding` marks a dynamic Var:
/// `^:dynamic` or `^{:dynamic true}`.
fn is_dynamic(binding: &SForm) -> bool {
    let Form::Meta { meta, form } = &binding.node else {
        return false;
    };
    let dynamic_key = |key: &SForm| matches!(&key.node, Form::Keyword(k) if k.ns.is_none() && k.name == "dynamic");
    let marked = match &meta.node {
        Form::Keyword(_) => dynamic_key(meta),
        Form::Map(pairs) => pairs
            .iter()
            .any(|(key, value)| dynamic_key(key) && matches!(value.node, Form::Bool(true))),
        _ => false,
    };
    marked || is_dynamic(form)
}

/// The number of top-level `def`s with a root and `defn`s of each
/// namespace and name.
fn definition_counts(forms: &[SForm]) -> HashMap<(String, String), usize> {
    let mut counts = HashMap::new();
    let mut ns = String::from("user");
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
            continue;
        }
        let name = match (match_def(form), defn_parts(form)) {
            (Some(decl), _) if decl.initializer.is_some() => decl.name.to_string(),
            (_, Some((_, name, _))) => name.name.clone(),
            _ => continue,
        };
        *counts.entry((ns.clone(), name)).or_insert(0) += 1;
    }
    counts
}

/// `(def name (clojure.core/fn methods...))` for `(defn name ...)`, the name
/// marked private for `defn-`; `None` for another form.
fn as_def(form: &SForm) -> Option<SForm> {
    let (binding, _, methods) = defn_parts(form)?;
    let span = form.span;
    let symbol = |name: Name| Spanned::new(Form::Symbol(name), span);
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let private =
        matches!(items[0].node.strip_meta(), Form::Symbol(head) if names_form(head, "defn-"));
    let binding = match private {
        true => Spanned::new(
            Form::Meta {
                meta: Box::new(Spanned::new(Form::Keyword(Name::simple("private")), span)),
                form: Box::new(binding.clone()),
            },
            span,
        ),
        false => binding.clone(),
    };
    let function = std::iter::once(symbol(Name::qualified(CORE_NS, "fn")))
        .chain(methods.iter().cloned())
        .collect();
    Some(Spanned::new(
        Form::List(vec![
            symbol(Name::simple("def")),
            binding,
            Spanned::new(Form::List(function), span),
        ]),
        span,
    ))
}

#[cfg(test)]
#[path = "../tests/unit/redefinitions/mod.rs"]
mod tests;

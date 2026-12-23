//! `clojure.lang.Indexed` implemented inline by a `deftype` or `defrecord`
//! (#1000).
//!
//! The runtime's `nth` already dispatches to two core capabilities for types it
//! does not index itself: `-nth` for `(nth coll i)` and `-nth-not-found` for
//! `(nth coll i not-found)`. This pass runs after inline implementations became
//! `extend-type` forms and renames the `nth` methods of a `clojure.lang.Indexed`
//! (or `Indexed`) section by arity: two parameters give `-nth` and three give
//! `-nth-not-found`. A multi-arity `(nth ([this i] ...) ([this i nf] ...))`
//! splits into one method per arity. `nth` in any other section, and any other
//! method of an `Indexed` section, is left for `extend-type` to report.

use crate::core_names::names_form;
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};

/// `forms` with the `nth` methods of every `Indexed` section of an
/// `extend-type` renamed to the core `nth` capabilities.
pub(crate) fn rename_indexed_nth(forms: Vec<SForm>) -> Vec<SForm> {
    forms.into_iter().map(rename_in_extension).collect()
}

/// `form` with its `Indexed` methods renamed when it is an `extend-type`.
fn rename_in_extension(form: SForm) -> SForm {
    let Form::List(items) = form.node.strip_meta() else {
        return form;
    };
    let is_extension = matches!(
        items.first().map(|head| head.node.strip_meta()),
        Some(Form::Symbol(head)) if names_form(head, "extend-type")
    );
    if !is_extension || items.len() < 3 {
        return form;
    }
    let mut indexed = false;
    let mut renamed: Vec<SForm> = items[..2].to_vec();
    for item in &items[2..] {
        match item.node.strip_meta() {
            Form::Symbol(section) => {
                indexed = section.ns.is_none()
                    && matches!(section.name.as_str(), "clojure.lang.Indexed" | "Indexed");
                renamed.push(item.clone());
            }
            Form::List(method) if indexed && is_nth(method) => {
                renamed.extend(capability_methods(method, item));
            }
            _ => renamed.push(item.clone()),
        }
    }
    Spanned::new(Form::List(renamed), form.span)
}

/// Whether the method list `method` defines `nth`.
fn is_nth(method: &[SForm]) -> bool {
    matches!(
        method.first().map(|name| name.node.strip_meta()),
        Some(Form::Symbol(name)) if name.ns.is_none() && name.name == "nth"
    )
}

/// The method `(nth ...)` at `item` as one `-nth` or `-nth-not-found` method
/// per arity; an arity of another size keeps the name `nth`.
fn capability_methods(method: &[SForm], item: &SForm) -> Vec<SForm> {
    let arities: Vec<Vec<SForm>> = match method.get(1).map(|first| first.node.strip_meta()) {
        Some(Form::List(_)) => method[1..]
            .iter()
            .filter_map(|arity| match arity.node.strip_meta() {
                Form::List(parts) => Some(parts.clone()),
                _ => None,
            })
            .collect(),
        _ => vec![method[1..].to_vec()],
    };
    arities
        .into_iter()
        .map(|parts| {
            let mut renamed = vec![Spanned::new(Form::sym(capability(&parts)), method[0].span)];
            renamed.extend(parts);
            Spanned::new(Form::List(renamed), item.span)
        })
        .collect()
}

/// The capability name for an arity whose parameter vector heads `parts`.
fn capability(parts: &[SForm]) -> &'static str {
    match parts.first().map(|params| params.node.strip_meta()) {
        Some(Form::Vector(params)) if params.len() == 2 => "-nth",
        Some(Form::Vector(params)) if params.len() == 3 => "-nth-not-found",
        _ => "nth",
    }
}

#[cfg(test)]
#[path = "../tests/unit/indexed_methods/mod.rs"]
mod tests;

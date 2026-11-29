//! `clojure.core`-qualified names in the compiled pipeline.
//!
//! Syntax quote qualifies every core reference (`clojure.core/+`,
//! `clojure.core/let`), so expanded macro output names core forms that way. The
//! pipeline treats `clojure.core/x` exactly like `x` wherever it recognizes a
//! built-in form, core macro, primitive, dynamic Var, or top-level definition
//! form. A qualified name never refers to a lexical local or to a same-named
//! definition of the current namespace; other namespaces are unaffected.

use clojure_syntax::Name;

/// The namespace whose qualified names alias the built-in vocabulary.
pub(crate) const CORE_NS: &str = "clojure.core";

/// Whether `ns` is the namespace qualifier of the built-in vocabulary.
pub(crate) fn is_core(ns: Option<&str>) -> bool {
    ns == Some(CORE_NS)
}

/// The built-in name spelled by `name`, unqualified or `clojure.core`-qualified.
///
/// Returns `None` for names qualified by any other namespace.
pub(crate) fn builtin_name(name: &Name) -> Option<&str> {
    (name.ns.is_none() || is_core(name.ns.as_deref())).then_some(name.name.as_str())
}

/// Whether `name` spells the built-in form `form`, with or without `clojure.core/`.
pub(crate) fn names_form(name: &Name, form: &str) -> bool {
    builtin_name(name) == Some(form)
}

#[cfg(test)]
#[path = "../tests/unit/core_names/mod.rs"]
mod tests;

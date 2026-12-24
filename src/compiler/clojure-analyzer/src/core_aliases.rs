//! Aliases of `clojure.core` in the compiled pipeline (#924).
//!
//! meander and xforms write `(:require [clojure.core :as c])` and then call
//! `c/inc` or `c/when-not`. The pipeline recognizes core forms, macros and
//! primitives only by the `clojure.core` qualifier ([`clojure_expand::core_names`]), so
//! [`canonicalize`] rewrites every `c/x` in code to `clojure.core/x` before
//! core-macro expansion. Each namespace's aliases come from its `ns` form and
//! from its top-level `(alias 'c 'clojure.core)` calls (#1255).
//!
//! Quoted data is left alone: `'c/x` stays `c/x`, as the JVM reads it. The
//! JVM's syntax-quote resolves `` `c/x `` to `clojure.core/x` while reading;
//! here a syntax-quote template that is evaluated as data at run time keeps
//! `c/x`, while one expanded by a build-time macro reaches this pass as code.

use crate::top_level::{form_aliases, form_ns};
use clojure_expand::{names_form, CORE_NS};
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashSet;

/// `forms` with every alias of `clojure.core` in code replaced by
/// `clojure.core`, each namespace using the aliases of its `ns` form and of
/// the top-level `alias` calls before the form.
pub(crate) fn canonicalize(forms: &[SForm]) -> Vec<SForm> {
    let mut aliases = HashSet::new();
    forms
        .iter()
        .map(|form| {
            if form_ns(form).is_some() {
                aliases = core_aliases(form);
                return form.clone();
            }
            aliases.extend(top_level_core_aliases(form));
            if aliases.is_empty() {
                form.clone()
            } else {
                rewrite(form, &aliases)
            }
        })
        .collect()
}

/// The aliases that `ns_form` gives `clojure.core`, other than its own name.
fn core_aliases(ns_form: &SForm) -> HashSet<String> {
    form_aliases(ns_form)
        .into_iter()
        .filter(|(alias, target)| target == CORE_NS && alias != CORE_NS)
        .map(|(alias, _)| alias)
        .collect()
}

/// The aliases of `clojure.core` that a top-level `(alias 'c 'clojure.core)`
/// call `form` declares for the forms after it (#1255).
fn top_level_core_aliases(form: &SForm) -> impl Iterator<Item = String> {
    clojure_reader::top_level_aliases(form)
        .into_iter()
        .filter(|(alias, target)| target == CORE_NS && alias != CORE_NS)
        .map(|(alias, _)| alias)
}

/// `form` with each alias qualifier in `aliases` replaced, outside `quote`.
fn rewrite(form: &SForm, aliases: &HashSet<String>) -> SForm {
    let node = match &form.node {
        Form::Symbol(name) => Form::Symbol(canonical(name, aliases)),
        Form::List(items) if is_quote(items) => return form.clone(),
        Form::List(items) => Form::List(rewrite_all(items, aliases)),
        Form::Vector(items) => Form::Vector(rewrite_all(items, aliases)),
        Form::Set(items) => Form::Set(rewrite_all(items, aliases)),
        Form::Map(pairs) => Form::Map(
            pairs
                .iter()
                .map(|(k, v)| (rewrite(k, aliases), rewrite(v, aliases)))
                .collect(),
        ),
        Form::Meta { meta, form: inner } => Form::Meta {
            meta: meta.clone(),
            form: Box::new(rewrite(inner, aliases)),
        },
        other => other.clone(),
    };
    Spanned::new(node, form.span)
}

/// Each of `items`, rewritten by [`rewrite`].
fn rewrite_all(items: &[SForm], aliases: &HashSet<String>) -> Vec<SForm> {
    items.iter().map(|item| rewrite(item, aliases)).collect()
}

/// `name`, requalified by `clojure.core` when its qualifier is an alias of it.
fn canonical(name: &Name, aliases: &HashSet<String>) -> Name {
    match name.ns.as_deref() {
        Some(ns) if aliases.contains(ns) => Name::qualified(CORE_NS, name.name.as_str()),
        _ => name.clone(),
    }
}

/// Whether `items` is a `(quote x)` form.
fn is_quote(items: &[SForm]) -> bool {
    matches!(items.first().map(|head| head.node.strip_meta()), Some(Form::Symbol(n)) if names_form(n, "quote"))
}

#[cfg(test)]
#[path = "../tests/unit/core_aliases/mod.rs"]
mod tests;

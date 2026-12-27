//! Namespace references that let one namespace call another's macros.
//!
//! [`Refs::from_forms`] reads the literal `(ns name (:require ...) (:use ...))`
//! declaration of a namespace group with the libspec grammar the analyzer and
//! the interpreter share ([`clojure_expand::namespace_decl`]): `:as` and
//! `:as-alias` aliases, `:refer` names or `:all`, and `:use`, which refers
//! every name unless `:only` lists them. Prefix lists arrive
//! flattened by [`clojure_expand::prefix_lists`]; dynamic `require` calls are not
//! recognized, so their macros are reachable only through the full namespace
//! name. A top-level `(alias 'a 'ns)` call of the group adds its alias, as
//! the JVM evaluates it before the forms after it (#1255).

use super::definition::head_is;
use clojure_expand::namespace_decl::{libspecs, Libspec};
use clojure_syntax::{Form, SForm};
use std::collections::HashMap;

/// Aliases, referred names and required namespaces of one namespace.
#[derive(Default)]
pub(super) struct Refs {
    aliases: HashMap<String, String>,
    referred: HashMap<String, String>,
    refer_all: Vec<String>,
    omitted: HashMap<String, Vec<String>>,
    renamed: HashMap<String, (String, String)>,
    required: Vec<String>,
}

impl Refs {
    /// Reads the first `ns` declaration among `forms` and the aliases of
    /// their top-level `(alias 'a 'ns)` calls (#1255); without either there
    /// are no refs.
    pub(super) fn from_forms(forms: &[SForm]) -> Self {
        let mut refs = Self::default();
        let declaration = forms
            .iter()
            .find(|form| head_is(form, &["ns"]))
            .map(|form| form.node.strip_meta());
        if let Some(Form::List(items)) = declaration {
            let clauses = items.get(2..).unwrap_or_default();
            libspecs(clauses)
                .into_iter()
                .for_each(|spec| refs.add(spec));
        }
        let top_level = forms.iter().flat_map(clojure_reader::top_level_aliases);
        refs.aliases.extend(top_level);
        refs
    }

    /// The namespace an alias names, if `alias` is one.
    pub(super) fn alias(&self, alias: &str) -> Option<&str> {
        self.aliases.get(alias).map(String::as_str)
    }

    /// Namespaces that may provide `name` unqualified, most specific first.
    pub(super) fn refer_targets<'r>(&'r self, name: &'r str) -> impl Iterator<Item = &'r str> {
        self.referred
            .get(name)
            .map(String::as_str)
            .into_iter()
            .chain(
                self.refer_all.iter().filter_map(move |target| {
                    self.refers_all(target, name).then_some(target.as_str())
                }),
            )
    }

    /// Whether `name` of namespace `target` is referred here, by name or by
    /// `:refer :all`/`:use`.
    pub(super) fn refers(&self, target: &str, name: &str) -> bool {
        self.referred.get(name).is_some_and(|from| from == target)
            || self
                .renamed
                .get(name)
                .is_some_and(|(from, _)| from == target)
            || (self.refer_all.iter().any(|from| from == target) && self.refers_all(target, name))
    }

    /// The original namespace and name of a macro referred under a new name.
    pub(super) fn renamed_target(&self, name: &str) -> Option<(&str, &str)> {
        self.renamed
            .get(name)
            .map(|(target, original)| (target.as_str(), original.as_str()))
    }

    /// Whether a wholesale referral allows this name.
    fn refers_all(&self, target: &str, name: &str) -> bool {
        !self
            .omitted
            .get(target)
            .is_some_and(|names| names.iter().any(|n| n == name))
    }

    /// Every namespace this declaration requires or uses.
    pub(super) fn required(&self) -> impl Iterator<Item = &str> {
        self.required.iter().map(String::as_str)
    }

    /// Records one libspec: every alias, the names it refers and the
    /// required namespace.
    fn add(&mut self, spec: Libspec) {
        for alias in spec.aliases {
            self.aliases.insert(alias.name, spec.lib.clone());
        }
        for name in spec.refers.referred() {
            self.referred.insert(name, spec.lib.clone());
        }
        for (original, renamed) in spec.refers.renamed() {
            self.renamed
                .insert(renamed.clone(), (spec.lib.clone(), original.clone()));
        }
        if spec.refers.all {
            self.refer_all.push(spec.lib.clone());
            self.omitted
                .entry(spec.lib.clone())
                .or_default()
                .extend(spec.refers.omitted().cloned());
        }
        self.required.push(spec.lib);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macroexpand/requires/mod.rs"]
mod tests;

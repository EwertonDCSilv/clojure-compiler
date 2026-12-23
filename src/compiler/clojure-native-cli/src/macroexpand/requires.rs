//! Namespace references that let one namespace call another's macros.
//!
//! [`Refs::from_forms`] reads the literal `(ns name (:require ...) (:use ...))`
//! declaration of a namespace group. A require spec is a bare namespace symbol
//! or a vector `[target & options]` with `:as`/`:as-alias` aliases and `:refer`
//! (a vector of names or `:all`); `(:use target)` refers every name, and
//! `(:use [target :only (names)])` the listed ones. Prefix lists arrive
//! flattened by [`crate::libspecs`]; dynamic `require` calls are not
//! recognized, so their macros are reachable only through the full namespace
//! name.

use super::definition::head_is;
use clojure_syntax::{Form, SForm};
use std::collections::HashMap;

/// Aliases, referred names and required namespaces of one namespace.
#[derive(Default)]
pub(super) struct Refs {
    aliases: HashMap<String, String>,
    referred: HashMap<String, String>,
    refer_all: Vec<String>,
    required: Vec<String>,
}

impl Refs {
    /// Reads the first `ns` declaration among `forms`; an absent one has no refs.
    pub(super) fn from_forms(forms: &[SForm]) -> Self {
        let mut refs = Self::default();
        let Some(Form::List(items)) = forms
            .iter()
            .find(|form| head_is(form, &["ns"]))
            .map(|form| form.node.strip_meta())
        else {
            return refs;
        };
        for clause in items.iter().skip(2) {
            let Form::List(parts) = clause.node.strip_meta() else {
                continue;
            };
            match parts.first().map(|head| head.node.strip_meta()) {
                Some(Form::Keyword(k)) if k.ns.is_none() && k.name == "require" => {
                    parts[1..]
                        .iter()
                        .for_each(|spec| refs.add_spec(spec, false));
                }
                Some(Form::Keyword(k)) if k.ns.is_none() && k.name == "use" => {
                    parts[1..].iter().for_each(|spec| refs.add_spec(spec, true));
                }
                _ => {}
            }
        }
        refs
    }

    /// The namespace an alias names, if `alias` is one.
    pub(super) fn alias(&self, alias: &str) -> Option<&str> {
        self.aliases.get(alias).map(String::as_str)
    }

    /// Namespaces that may provide `name` unqualified, most specific first.
    pub(super) fn refer_targets<'r>(&'r self, name: &str) -> impl Iterator<Item = &'r str> {
        self.referred
            .get(name)
            .map(String::as_str)
            .into_iter()
            .chain(self.refer_all.iter().map(String::as_str))
    }

    /// Whether `name` of namespace `target` is referred here, by name or by
    /// `:refer :all`/`:use`.
    pub(super) fn refers(&self, target: &str, name: &str) -> bool {
        self.referred.get(name).is_some_and(|from| from == target)
            || self.refer_all.iter().any(|from| from == target)
    }

    /// Every namespace this declaration requires or uses.
    pub(super) fn required(&self) -> impl Iterator<Item = &str> {
        self.required.iter().map(String::as_str)
    }

    /// Records one require spec; `use` specs refer every name.
    fn add_spec(&mut self, spec: &SForm, use_all: bool) {
        let (target, options) = match spec.node.strip_meta() {
            Form::Symbol(name) => (name.to_string(), &[][..]),
            Form::Vector(items) => match items.first().map(|head| head.node.strip_meta()) {
                Some(Form::Symbol(name)) => (name.to_string(), &items[1..]),
                _ => return,
            },
            _ => return,
        };
        if use_all && !has_only(options) {
            self.refer_all.push(target.clone());
        }
        for pair in options.chunks_exact(2) {
            self.add_option(&target, &pair[0], &pair[1]);
        }
        self.required.push(target);
    }

    /// Applies one `:as`, `:as-alias`, `:refer` or `:use`'s `:only` option of a
    /// require spec.
    fn add_option(&mut self, target: &str, key: &SForm, value: &SForm) {
        let Form::Keyword(key) = key.node.strip_meta() else {
            return;
        };
        match (key.name.as_str(), value.node.strip_meta()) {
            ("as" | "as-alias", Form::Symbol(alias)) => {
                self.aliases.insert(alias.name.clone(), target.to_owned());
            }
            ("refer", Form::Keyword(all)) if all.name == "all" => {
                self.refer_all.push(target.to_owned())
            }
            ("refer" | "only", Form::Vector(names) | Form::List(names)) => {
                for name in names {
                    if let Form::Symbol(name) = name.node.strip_meta() {
                        self.referred.insert(name.name.clone(), target.to_owned());
                    }
                }
            }
            _ => {}
        }
    }
}

/// Whether the `options` of a `:use` spec carry `:only`, which refers the
/// listed names instead of every name.
fn has_only(options: &[SForm]) -> bool {
    options
        .chunks_exact(2)
        .any(|pair| matches!(pair[0].node.strip_meta(), Form::Keyword(k) if k.name == "only"))
}

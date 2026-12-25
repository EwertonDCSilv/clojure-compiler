//! Build-time access to the functions of required namespaces (#923).
//!
//! On the JVM a macro body may call any public function of a namespace its
//! namespace requires, by alias, `:refer` or full name. Before a namespace's
//! macros are defined, [`Helpers::import`] installs those functions in its
//! interpreter. A required namespace that defines macros already has an
//! interpreter; any other one gets its own on first use, built from the `ns`
//! form and top-level definitions [`Helpers::record`] kept for it, with its
//! own requires imported first. Dependencies are expanded before their
//! dependents, so each required namespace has been recorded by then.
//!
//! Only required namespaces that a symbol of the namespace names, through an
//! alias, the full name or `:refer`, are imported, so a build evaluates no
//! namespace its macros cannot reach. The `clojure.*` namespaces the
//! compiler embeds are never imported: the interpreter provides their
//! build-time functions itself (`clojure.string/join`,
//! `clojure.java.io/resource`), which the compiled sources of those
//! namespaces cannot replace. Any other `clojure.*` namespace, a library on
//! the source path such as `clojure.tools.macro`, is imported like any
//! namespace (#1124). A definition the interpreter cannot
//! evaluate is skipped, as for the macro namespace's own helpers; calling it
//! fails with E0130.

use super::definition::{definition_name, head_is, DEFINITION_HEADS};
use super::namespace::NamespaceMacros;
use super::requires::Refs;
use super::Registry;
use crate::session::BuildSession;
use clojure_syntax::{Form, SForm};
use std::collections::{HashMap, HashSet};

/// Prefix of the namespaces whose build-time functions the interpreter may own.
const CLOJURE: &str = "clojure.";

/// Whether the interpreter provides the build-time functions of `namespace`:
/// `clojure.core` and the `clojure.*` namespaces the compiler embeds.
fn interpreter_owned(namespace: &str) -> bool {
    namespace.starts_with(CLOJURE)
        && (namespace == "clojure.core"
            || crate::project::BUILTIN_MODULES
                .iter()
                .any(|(name, _)| *name == namespace))
}

/// Recorded definitions and lazily built interpreters of the namespaces that
/// define no macros.
#[derive(Default)]
pub(super) struct Helpers {
    /// The `ns` form and top-level definitions of each recorded namespace.
    sources: HashMap<String, Vec<SForm>>,
    /// Interpreters built so far, by namespace.
    built: HashMap<String, NamespaceMacros>,
    /// Namespaces whose interpreter is being built, so a cycle stops.
    building: HashSet<String>,
}

impl Helpers {
    /// Keeps the `ns` form and the top-level definitions among `forms`, the
    /// expanded forms of `namespace`, in source order.
    pub(super) fn record(&mut self, namespace: &str, forms: &[SForm]) {
        let kept = clojure_analyzer::splice_top_level_do(forms)
            .into_iter()
            .filter(|form| head_is(form, &["ns"]) || head_is(form, &DEFINITION_HEADS));
        self.sources
            .entry(namespace.to_owned())
            .or_default()
            .extend(kept);
    }

    /// Installs in `into` the functions of every namespace that `refs`
    /// requires and a symbol of `forms` names, looking up macro namespaces in
    /// `registry`.
    ///
    /// # Errors
    ///
    /// Returns the bootstrap core's failure message when an interpreter cannot
    /// be created.
    pub(super) fn import(
        &mut self,
        into: &mut NamespaceMacros,
        forms: &[SForm],
        refs: &Refs,
        registry: &Registry,
        session: &BuildSession,
    ) -> Result<(), String> {
        let named = named_namespaces(forms, refs);
        let imported = |target: &&str| named.contains(*target) && !interpreter_owned(target);
        for target in refs.required().filter(imported) {
            self.build(target, registry, session)?;
            let source = registry.get(target).or_else(|| self.built.get(target));
            if let Some(source) = source {
                source.export_to(target, into, |name| refs.refers(target, name));
            }
        }
        Ok(())
    }

    /// Builds the interpreter of the recorded namespace `target`, unless it
    /// defines macros, was already built or was never recorded.
    fn build(
        &mut self,
        target: &str,
        registry: &Registry,
        session: &BuildSession,
    ) -> Result<(), String> {
        if registry.contains_key(target)
            || self.built.contains_key(target)
            || !self.building.insert(target.to_owned())
        {
            return Ok(());
        }
        let Some(forms) = self.sources.get(target).cloned() else {
            return Ok(());
        };
        let mut helper = NamespaceMacros::new(session)?;
        let refs = Refs::from_forms(&forms);
        self.import(&mut helper, &forms, &refs, registry, session)?;
        for form in &forms {
            match head_is(form, &["ns"]) {
                true => helper.enter_namespace(form),
                false => helper.remember(form, definition_name(form)),
            }
        }
        self.built.insert(target.to_owned(), helper);
        Ok(())
    }
}

/// The required namespaces that some symbol of `forms`, outside the `ns`
/// form, names: qualified by an alias or the namespace's name, or unqualified
/// and referred from it. With `:refer :all` or `:use`, any unqualified symbol
/// may come from the target, so every such target is named, not only the
/// first: a `:use` of `clojure.set` must not hide a later `:use` of a helper
/// namespace.
fn named_namespaces(forms: &[SForm], refs: &Refs) -> HashSet<String> {
    let required: Vec<&str> = refs.required().collect();
    let mut named = HashSet::new();
    let mut pending: Vec<&SForm> = forms.iter().filter(|f| !head_is(f, &["ns"])).collect();
    while let Some(form) = pending.pop() {
        match &form.node {
            Form::Symbol(symbol) => {
                let names_target = |ns: &&&str| match symbol.ns.as_deref() {
                    Some(qualifier) => refs.alias(qualifier).unwrap_or(qualifier) == **ns,
                    None => refs.refers(ns, &symbol.name),
                };
                named.extend(
                    required
                        .iter()
                        .filter(names_target)
                        .map(|ns| ns.to_string()),
                );
            }
            Form::List(items) | Form::Vector(items) | Form::Set(items) => pending.extend(items),
            Form::Map(pairs) => pending.extend(pairs.iter().flat_map(|(k, v)| [k, v])),
            Form::Meta { meta, form } => pending.extend([&**meta, &**form]),
            _ => {}
        }
    }
    named
}

#[cfg(test)]
#[path = "../../tests/unit/macroexpand/helpers/mod.rs"]
mod tests;

//! Compiled-core definitions the interpreter loads when code first names
//! them (#1235).
//!
//! The interpreter defines a bootstrap core and the compiled core's tranche
//! (see [`crate::core_tranche`]). Any other `clojure.core` function exists
//! once, in `core_compiled.clj`: when an evaluated symbol resolves to nothing
//! and the compiled core defines it, [`Interp::resolve_symbol`] evaluates its
//! definition, and the definitions it reaches that the interpreter lacks, in
//! `clojure.core`, then resolves the symbol again. The functions a host
//! interop call lowers to (`__cljn-host-*`, see [`crate::host_interop`]) load
//! the same way. A definition that calls a runtime primitive the interpreter
//! does not provide loads, and fails with that primitive's name when called.
//!
//! The CLI's build session indexes the compiled core once and gives every
//! interpreter the same [`CompiledDefinitions`] through
//! [`Interp::declare_compiled_definitions`]; an interpreter without them
//! loads nothing.

use crate::core_tranche::{defined_name, reached_definitions};
use crate::inventory::Support;
use crate::{Control, Interp, E};
use clojure_span::Span;
use clojure_syntax::{Name, SForm};
use clojure_value::{Scope, Value};
use std::collections::HashMap;
use std::rc::Rc;

/// The top-level definitions of the compiled core, in source order, indexed
/// by the name each defines.
#[derive(Default)]
pub struct CompiledDefinitions {
    forms: Vec<SForm>,
    index: HashMap<String, usize>,
}

impl CompiledDefinitions {
    /// Indexes the `def`, `defn`, `defn-`, `defonce` and `defprotocol` forms of `core`, the
    /// forms of `core_compiled.clj`; a later definition of a name wins.
    pub fn new(core: &[SForm]) -> Self {
        let forms: Vec<SForm> = core
            .iter()
            .filter(|form| defined_name(form).is_some())
            .cloned()
            .collect();
        let index = forms
            .iter()
            .enumerate()
            .filter_map(|(at, form)| defined_name(form).map(|name| (name.to_owned(), at)))
            .collect();
        Self { forms, index }
    }

    /// Whether the compiled core defines `name`.
    pub(crate) fn defines(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }

    /// The definition of `root` and of every definition it reaches whose name
    /// `defined` reports absent, in source order.
    fn reachable(&self, root: &str, defined: impl Fn(&str) -> bool) -> Vec<SForm> {
        let lookup = |name: &str| self.index.get(name).map(|&at| &self.forms[at]);
        let reached = reached_definitions(lookup, [root], defined);
        self.forms
            .iter()
            .filter(|form| defined_name(form).is_some_and(|name| reached.contains(name)))
            .cloned()
            .collect()
    }
}

impl Interp {
    /// Gives this interpreter the compiled-core definitions it loads on
    /// demand (see the module documentation).
    pub fn declare_compiled_definitions(&mut self, definitions: Rc<CompiledDefinitions>) {
        self.compiled_definitions = definitions;
    }

    /// Resolves symbol `n` in `env`, as [`Interp::resolve`], except that an
    /// unresolved `Class/FIELD` reads a registered static field, a class name
    /// is its class name symbol, and an unresolved core name the compiled
    /// core defines, or a name of an embedded namespace not loaded yet, is
    /// loaded first.
    ///
    /// # Errors
    ///
    /// Returns the resolution failure, or the failure of loading the
    /// definition.
    pub(crate) fn resolve_symbol(&mut self, n: &Name, env: &Option<Rc<Scope>>, span: Span) -> E {
        if n.ns.is_some()
            && self.qualified_global(n).is_none()
            && self.load_referenced_namespace(n)?
        {
            return self.resolve(n, env, span);
        }
        let resolved = self.resolve(n, env, span);
        if resolved.is_ok() {
            return resolved;
        }
        if let Some(read) = self.static_field_form(n, span) {
            return self.eval(&read, env);
        }
        if let Some(class) = self.class_symbol(n) {
            return Ok(class);
        }
        if self.load_on_demand(n)? {
            return self.resolve(n, env, span);
        }
        resolved
    }

    /// Loads the embedded namespace that qualified symbol `n` names, directly
    /// or through an alias, when it is not loaded yet (#1236); returns
    /// whether it loaded.
    fn load_referenced_namespace(&mut self, n: &Name) -> Result<bool, Control> {
        let Some(qualifier) = n.ns.as_deref() else {
            return Ok(false);
        };
        let lib = self
            .aliases
            .get(qualifier)
            .map_or(qualifier, String::as_str);
        if !self.is_builtin_namespace(lib) {
            return Ok(false);
        }
        let lib = lib.to_owned();
        Ok(self.load_namespace(&lib)?)
    }

    /// Loads the compiled-core definition of core name `n` and the
    /// definitions it reaches; returns whether `n` was one to load: named
    /// unqualified, where `(:refer-clojure :exclude ...)` does not hide it,
    /// or as `clojure.core/n`, and defined by the compiled core but not by
    /// this interpreter.
    pub(crate) fn load_on_demand(&mut self, n: &Name) -> Result<bool, Control> {
        let core_name = match n.ns.as_deref() {
            None => !self.code_shadows_core(&n.name),
            Some(ns) => ns == crate::namespace::CORE_NS,
        };
        if !core_name || !self.compiled_definitions.defines(&n.name) || self.core_defines(&n.name) {
            return Ok(false);
        }
        let definitions = Rc::clone(&self.compiled_definitions);
        let forms = definitions.reachable(&n.name, |name| self.core_defines(name));
        self.load_core_forms(&forms)?;
        Ok(true)
    }
}

impl Interp {
    /// Whether this interpreter defines core name `name` itself: a head or a
    /// macro it evaluates, a `clojure.core` definition, or a native. A user
    /// definition of the same simple name does not count, so a compiled-core
    /// function that calls `abs` loads the core's `abs` beside a user's
    /// `(defn abs ...)` instead of calling it.
    fn core_defines(&self, name: &str) -> bool {
        match self.support(name) {
            Support::Head | Support::Macro => true,
            Support::Absent => false,
            Support::Value => {
                self.globals
                    .contains_key(&format!("{}/{name}", crate::namespace::CORE_NS))
                    || matches!(self.globals.get(name), Some(Value::Native(_)))
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/core_on_demand/mod.rs"]
mod tests;

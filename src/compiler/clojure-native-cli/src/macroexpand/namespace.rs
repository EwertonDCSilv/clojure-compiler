//! The macros, build-time helpers and interpreter of one namespace.
//!
//! Each namespace that defines macros owns one bootstrap [`Interp`]; its macros
//! are interpreted closures that must run in that interpreter, so they keep
//! seeing the namespace's own helpers when another namespace calls them.

use clojure_interp::{GensymCounter, Interp};
use clojure_syntax::SForm;
use clojure_value::Value;
use std::collections::{HashMap, HashSet};

/// The interpreter state and macro table of one namespace.
pub(super) struct NamespaceMacros {
    interp: Interp,
    macros: HashMap<String, Value>,
    private: HashSet<String>,
    /// Definitions the interpreter could not evaluate, each with its reason,
    /// reported on failures.
    skipped: Vec<String>,
}

impl NamespaceMacros {
    /// Creates the interpreter with its bootstrap core, drawing generated names
    /// from the build's shared `gensym` counter.
    ///
    /// # Errors
    ///
    /// Returns the core's evaluation failure message.
    pub(super) fn new(gensym: &GensymCounter) -> Result<Self, String> {
        Ok(Self {
            interp: Interp::with_core_and_gensym(gensym.clone())?,
            macros: HashMap::new(),
            private: HashSet::new(),
            skipped: Vec::new(),
        })
    }

    /// Evaluates a macro's `fn` form and registers it under `name`.
    ///
    /// # Errors
    ///
    /// Returns the interpreter's message when the function cannot be built.
    pub(super) fn install(
        &mut self,
        name: &str,
        private: bool,
        function: &SForm,
    ) -> Result<(), String> {
        let value = self.interp.eval_top(function).map_err(|error| error.msg)?;
        self.macros.insert(name.to_owned(), value);
        if private {
            self.private.insert(name.to_owned());
        }
        Ok(())
    }

    /// Whether `name` is a macro of this namespace.
    pub(super) fn has(&self, name: &str) -> bool {
        self.macros.contains_key(name)
    }

    /// Whether the macro `name` is private to this namespace.
    pub(super) fn is_private(&self, name: &str) -> bool {
        self.private.contains(name)
    }

    /// Calls the macro `name` with `&form`, `&env` and argument values while
    /// `*ns*` names `caller`, the namespace being compiled, as on the JVM.
    ///
    /// # Errors
    ///
    /// Returns the interpreter's message for a missing macro or a failing call.
    pub(super) fn invoke(
        &mut self,
        name: &str,
        caller: &str,
        args: Vec<Value>,
    ) -> Result<Value, String> {
        let function = self
            .macros
            .get(name)
            .cloned()
            .ok_or_else(|| format!("macro {name} não definida"))?;
        self.interp.set_namespace(caller);
        self.interp
            .invoke_pub(&function, args)
            .map_err(|error| error.msg)
    }

    /// Evaluates the group's `ns` form, so build-time definitions resolve its
    /// `:require … :as` aliases (`str/replace`, #429).
    pub(super) fn enter_namespace(&mut self, form: &SForm) {
        // An `ns` form only records names; the interpreter never rejects it.
        let _ = self.interp.eval_top(form);
    }

    /// Evaluates a top-level definition so later macro bodies can call it.
    ///
    /// A definition the interpreter rejects is recorded with the reason
    /// instead of failing the build; the compiled program still receives it.
    pub(super) fn remember(&mut self, form: &SForm, name: String) {
        if let Err(error) = self.interp.eval_top(form) {
            self.skipped.push(format!("{name} ({})", error.msg));
        }
    }

    /// Names of definitions that could not be evaluated, if any.
    pub(super) fn skipped_note(&self) -> Option<String> {
        (!self.skipped.is_empty()).then(|| {
            format!(
                "definições não avaliadas em build-time: {}",
                self.skipped.join(", ")
            )
        })
    }
}

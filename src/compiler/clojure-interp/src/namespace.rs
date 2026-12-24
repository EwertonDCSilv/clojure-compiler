//! Current-namespace state of the bootstrap interpreter (`*ns*`, issue #256).
//!
//! `ns` forms and the CLI's macro expander set the current namespace. As on the
//! JVM, the expander makes `*ns*` name the namespace being compiled while a macro
//! expands, so a macro such as `io.pedestal.log/debug` sees its caller.
//! Interpreter namespaces are names only: `*ns*` is the namespace's symbol rather
//! than a namespace object, and `ns-name` returns that symbol.
//!
//! An `ns` form also records its `(:require [lib :as alias])` aliases (#429).
//! Globals stay in one flat table; the few library functions the interpreter
//! provides by qualified name (`clojure.string/join`) are stored under that
//! name, and a qualified symbol resolves to them through the alias or the full
//! namespace before falling back to its simple name. A class qualifier such as
//! `Math` never falls back (#870): the host members the interpreter provides
//! are stored under their `Class/member` names.
//!
//! The `ns` form's `:refer` lists, `:refer :all`, `(:use lib)` and
//! `(:use [lib :only (names)])` are recorded as [`Referrals`] (#1124): an
//! unqualified symbol with no global of its simple name resolves to the
//! referred `lib/name` entry, so `(:require [clojure.string :refer [join]])`
//! makes `join` reach the interpreter's `clojure.string/join`.
//!
//! A `require` call outside the `ns` form (#1233) adds the aliases and
//! referrals of its libspecs to those of the current namespace.

use crate::{value_to_form, EvalError, Interp, E};
use clojure_expand::namespace_decl::{libspec, libspecs, Clause, Libspec};
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{Scope, Value};
use std::collections::HashMap;
use std::rc::Rc;

/// The namespace of the bootstrap core.
const CORE_NS: &str = "clojure.core";

impl Interp {
    /// Makes `ns` the current namespace: `*ns*` evaluates to its symbol.
    ///
    /// `str`, `name` of `ns-name` and printing give the name as on the JVM.
    pub fn set_namespace(&mut self, ns: &str) {
        self.current_ns = ns.to_string();
        self.define("*ns*", Value::symbol(Name::simple(ns)));
    }

    /// Evaluates an `ns` form's arguments: the name and its require aliases.
    pub(crate) fn enter_namespace(&mut self, args: &[SForm]) {
        if let Some(Form::Symbol(n)) = args.first().map(|f| f.node.strip_meta()) {
            let ns = n.name.clone();
            self.set_namespace(&ns);
        }
        let specs = libspecs(args.get(1..).unwrap_or_default());
        self.aliases = specs
            .iter()
            .filter(|spec| spec.clause == Clause::Require)
            .filter_map(|spec| Some((spec.first_alias()?.to_owned(), spec.lib.clone())))
            .collect();
        self.referrals = Referrals::default();
        specs.iter().for_each(|spec| self.referrals.add(spec));
    }

    /// `(require spec...)`: evaluates each libspec and adds its `:as` alias
    /// and its `:refer` names to the current namespace, as an `ns` form's
    /// `:require` clause records them. Returns nil.
    ///
    /// The interpreter loads no files: a libspec only names a namespace whose
    /// functions the interpreter already provides, and naming an unknown one
    /// is not an error, unlike the JVM's `FileNotFoundException`. Flags such
    /// as `:reload` and prefix lists are ignored.
    ///
    /// # Errors
    ///
    /// Returns the failure of an argument, or an error for a libspec that has
    /// no source form, such as a function.
    pub(crate) fn sf_require(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        for arg in args {
            let value = self.eval(arg, env)?;
            let spec = value_to_form(&value, span).map_err(|msg| EvalError::at(msg, span))?;
            let Some(spec) = libspec(&spec, Clause::Require) else {
                continue;
            };
            if let Some(alias) = spec.first_alias() {
                self.aliases.insert(alias.to_owned(), spec.lib.clone());
            }
            self.referrals.add(&spec);
        }
        Ok(Value::Nil)
    }

    /// Records every unqualified global of the loaded bootstrap core also under
    /// `clojure.core/<name>`.
    ///
    /// INVARIANT: a qualified `clojure.core/x`, which syntax-quote output names,
    /// always denotes the core binding. A namespace that excludes `list` and
    /// defines its own replaces only the unqualified entry of the flat table
    /// (ADR-0028 G2, #982). Interpreted core functions still resolve their
    /// unqualified references through that entry.
    pub(crate) fn record_core_globals(&mut self) {
        let core: Vec<(String, Value)> = self
            .globals
            .iter()
            .filter(|(name, _)| !name.contains('/'))
            .map(|(name, value)| (format!("{CORE_NS}/{name}"), value.clone()))
            .collect();
        self.globals.extend(core);
    }

    /// Stores the definition `name` of the current namespace; a definition of
    /// `clojure.core` itself also replaces its qualified entry.
    pub(crate) fn store_definition(&mut self, name: String, value: Value) {
        if self.current_ns == CORE_NS {
            self.globals
                .insert(format!("{CORE_NS}/{name}"), value.clone());
        }
        self.globals.insert(name, value);
    }

    /// `(defonce name init)`: evaluates `init` and defines `name` the first
    /// time this namespace evaluates a `defonce` of it; later ones return nil
    /// without evaluating `init`, as the JVM keeps the bound Var (#1113).
    ///
    /// A `defonce` after a plain `def` of the same name still redefines it,
    /// since the flat global table cannot tell the namespace's definitions
    /// from the core's.
    pub(crate) fn sf_defonce(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let Some(Form::Symbol(name)) = args.first().map(|f| f.node.strip_meta()) else {
            return Err(EvalError::at("defonce requer um símbolo", span).into());
        };
        if !self
            .onces
            .insert(format!("{}/{}", self.current_ns, name.name))
        {
            return Ok(Value::Nil);
        }
        self.sf_def(args, env, span)
    }

    /// The global stored under `n`'s qualified name, its qualifier resolved
    /// through the current aliases; `None` for an unqualified symbol.
    pub(crate) fn qualified_global(&self, n: &Name) -> Option<&Value> {
        let qualifier = n.ns.as_deref()?;
        let ns = self
            .aliases
            .get(qualifier)
            .map_or(qualifier, String::as_str);
        self.globals.get(&format!("{ns}/{}", n.name))
    }

    /// The global `n` names: its qualified entry, else the simple name of `n`,
    /// unless its qualifier names a Java class. `Math/pow` never resolves to a
    /// `pow` of the namespace, which may call `Math/pow` itself (#870).
    pub(crate) fn global(&self, n: &Name) -> Option<&Value> {
        self.qualified_global(n)
            .or_else(|| {
                let class = n.ns.as_deref().is_some_and(|q| self.names_class(q));
                (!class).then(|| self.globals.get(&n.name)).flatten()
            })
            .or_else(|| self.referred_global(n))
    }

    /// The global of another namespace that the unqualified `n` names
    /// through the current `ns` form's referrals.
    fn referred_global(&self, n: &Name) -> Option<&Value> {
        if n.ns.is_some() {
            return None;
        }
        self.referrals
            .sources(&n.name)
            .find_map(|ns| self.globals.get(&format!("{ns}/{}", n.name)))
    }

    /// Whether `qualifier` is a class name rather than a namespace or an alias:
    /// its last segment is capitalized, as `Math` and `java.lang.Math`.
    fn names_class(&self, qualifier: &str) -> bool {
        let last = qualifier.rsplit('.').next().unwrap_or(qualifier);
        !self.aliases.contains_key(qualifier) && last.starts_with(|c: char| c.is_ascii_uppercase())
    }
}

/// Names an `ns` form refers from other namespaces: by name, or every name
/// of a namespace.
#[derive(Default)]
pub(crate) struct Referrals {
    /// Referred name to its namespace.
    names: HashMap<String, String>,
    /// Namespaces referred with `:refer :all` or a `:use` without `:only`.
    all: Vec<String>,
}

impl Referrals {
    /// Records the referrals of one parsed libspec.
    pub(crate) fn add(&mut self, spec: &Libspec) {
        for name in &spec.refers.names {
            self.names.insert(name.clone(), spec.lib.clone());
        }
        if spec.refers.all {
            self.all.push(spec.lib.clone());
        }
    }

    /// The namespaces that may provide the unqualified `name`, the one that
    /// refers it by name first.
    pub(crate) fn sources<'r>(&'r self, name: &str) -> impl Iterator<Item = &'r str> {
        self.names
            .get(name)
            .map(String::as_str)
            .into_iter()
            .chain(self.all.iter().map(String::as_str))
    }
}

#[cfg(test)]
#[path = "../tests/unit/namespace/mod.rs"]
mod tests;

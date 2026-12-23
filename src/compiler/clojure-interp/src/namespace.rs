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

use crate::Interp;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::Value;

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
        self.aliases = args.iter().flat_map(require_aliases).collect();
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
        self.qualified_global(n).or_else(|| {
            let class = n.ns.as_deref().is_some_and(|q| self.names_class(q));
            (!class).then(|| self.globals.get(&n.name)).flatten()
        })
    }

    /// Whether `qualifier` is a class name rather than a namespace or an alias:
    /// its last segment is capitalized, as `Math` and `java.lang.Math`.
    fn names_class(&self, qualifier: &str) -> bool {
        let last = qualifier.rsplit('.').next().unwrap_or(qualifier);
        !self.aliases.contains_key(qualifier) && last.starts_with(|c: char| c.is_ascii_uppercase())
    }
}

/// The `(alias, namespace)` pairs of one `ns` clause, when it is `:require`.
fn require_aliases(clause: &SForm) -> Vec<(String, String)> {
    let Form::List(items) = &clause.node else {
        return Vec::new();
    };
    match items.split_first() {
        Some((head, specs)) if matches!(&head.node, Form::Keyword(k) if k.name == "require") => {
            specs.iter().filter_map(spec_alias).collect()
        }
        _ => Vec::new(),
    }
}

/// The alias of a `[lib :as alias]` (or `:as-alias`) spec.
fn spec_alias(spec: &SForm) -> Option<(String, String)> {
    let Form::Vector(parts) = &spec.node else {
        return None;
    };
    let Form::Symbol(lib) = &parts.first()?.node else {
        return None;
    };
    parts
        .windows(2)
        .find_map(|pair| match (&pair[0].node, &pair[1].node) {
            (Form::Keyword(k), Form::Symbol(alias)) if k.name == "as" || k.name == "as-alias" => {
                Some((alias.name.clone(), lib.name.clone()))
            }
            _ => None,
        })
}

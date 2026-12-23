//! `:refer` and `:use` resolution for compiled code (issue #244).
//!
//! An `ns` form's `(:require [target :refer [a b]])`, `(:require [target :refer
//! :all])`, `(:use target)` and `(:use [target :only [a b]])` make names of
//! `target` resolvable unqualified in that namespace. [`form_refers`] collects them
//! per namespace before analysis; [`Analyzer::referred`] resolves a name after the
//! namespace's own definitions and project-global names and before `clojure.core`,
//! as on the JVM. A referred name resolves only to a definition that `target`
//! actually compiles; names referred from a namespace that only defines macros
//! are expanded before analysis and never reach this lookup.
//!
//! `:rename {orig new}` makes `new` stand for `target/orig` in calls and values,
//! after locals, and hides `orig` from the explicit refers (#924);
//! `(:refer-clojure :rename {orig new})` does the same for `clojure.core/orig`
//! (#871). `:only` is not interpreted: a namespace's own definitions already
//! take precedence over `clojure.core`. The `:exclude` names are recorded for
//! the namespace mapping tables of `ns-map` and `resolve` (#1115). The core
//! exclusions and renames also form the namespace's [`NsEnv`], with which
//! core-macro expansion and [`Analyzer::shadows_core_operator`] decide whether
//! an operator still names `clojure.core`; a renamed core macro expands under
//! its new name (#1147).
//!
//! The same pass records `(:import pkg.Class)`, `(:import (pkg A B))` and
//! `[pkg A B]` specs as short class names of that namespace, which
//! [`Analyzer::host_class`](crate::analysis::Analyzer) resolves through the
//! host-class registry (ADR-0021, #326).

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::top_level::mangle;
use clojure_diagnostics::Diagnostic;
use clojure_expand::{classify_head, Head, NsEnv, CORE_NS};
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// The names one namespace refers from other namespaces.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct NamespaceRefers {
    /// Explicitly referred simple name -> its target namespace.
    pub(crate) names: HashMap<String, String>,
    /// Namespaces referred wholesale (`:refer :all`, `:use` without `:only`).
    pub(crate) all: Vec<String>,
    /// Imported short class name -> its fully qualified name (`:import`).
    pub(crate) imports: HashMap<String, String>,
    /// `:rename` new name -> its target namespace and original name.
    pub(crate) renames: HashMap<String, (String, String)>,
    /// The `(:refer-clojure :exclude [names])` names, which only the namespace
    /// mapping tables read (#1115).
    pub(crate) core_excludes: Vec<String>,
    /// The core mappings of [`Self::core_excludes`] and the `clojure.core`
    /// renames, which decide what an operator symbol names (#1147).
    pub(crate) core_env: NsEnv,
}

/// Whether `form` is the unqualified keyword `name`.
fn keyword_is(form: &SForm, name: &str) -> bool {
    matches!(form.node.strip_meta(), Form::Keyword(k) if k.ns.is_none() && k.name == name)
}

/// Text of a symbol form, namespace included.
fn symbol_text(form: &SForm) -> Option<String> {
    match form.node.strip_meta() {
        Form::Symbol(s) => Some(s.to_string()),
        _ => None,
    }
}

impl NamespaceRefers {
    /// Records the names of one `[target & options]` spec; `names_key` is
    /// `"refer"` for `:require` and `"only"` for `:use`, whose spec without that
    /// option refers everything.
    fn add_spec(&mut self, spec: &[SForm], names_key: &str) {
        let Some(target) = spec.first().and_then(symbol_text) else {
            return;
        };
        let option = spec[1..]
            .chunks_exact(2)
            .find(|pair| keyword_is(&pair[0], names_key))
            .map(|pair| &pair[1]);
        match option.map(|value| value.node.strip_meta()) {
            Some(Form::Vector(names)) => {
                for name in names.iter().filter_map(symbol_text) {
                    self.names.insert(name, target.clone());
                }
            }
            Some(Form::Keyword(k)) if k.name == "all" => self.all.push(target.clone()),
            None if names_key == "only" => self.all.push(target.clone()),
            _ => {}
        }
        self.add_renames(spec, &target);
    }

    /// Records the `:rename {orig new}` pairs of one spec of `target`.
    fn add_renames(&mut self, spec: &[SForm], target: &str) {
        let renames = spec[1..]
            .chunks_exact(2)
            .find(|pair| keyword_is(&pair[0], "rename"))
            .map(|pair| pair[1].node.strip_meta());
        let Some(Form::Map(pairs)) = renames else {
            return;
        };
        for (original, new) in pairs {
            if let (Some(original), Some(new)) = (symbol_text(original), symbol_text(new)) {
                self.names.remove(&original);
                self.renames.insert(new, (target.to_string(), original));
            }
        }
    }

    /// Records the `:exclude [names]` of one `(:refer-clojure ...)` clause.
    fn add_core_excludes(&mut self, clause: &[SForm]) {
        let excludes = clause[1..]
            .chunks_exact(2)
            .find(|pair| keyword_is(&pair[0], "exclude"))
            .map(|pair| pair[1].node.strip_meta());
        if let Some(Form::Vector(names) | Form::List(names)) = excludes {
            self.core_excludes
                .extend(names.iter().filter_map(symbol_text));
        }
    }

    /// Records one `:import` spec: `pkg.Class`, or `(pkg A B)`/`[pkg A B]`.
    fn add_import(&mut self, spec: &SForm) {
        let classes: Vec<String> = match spec.node.strip_meta() {
            Form::Symbol(_) => symbol_text(spec).into_iter().collect(),
            Form::List(items) | Form::Vector(items) => {
                let Some((package, names)) = items.split_first() else {
                    return;
                };
                let Some(package) = symbol_text(package) else {
                    return;
                };
                names
                    .iter()
                    .filter_map(symbol_text)
                    .map(|name| format!("{package}.{name}"))
                    .collect()
            }
            _ => return,
        };
        for class in classes {
            let short = class.rsplit('.').next().unwrap_or(&class).to_string();
            self.imports.insert(short, class);
        }
    }

    /// Records every spec of one `(:require ...)`, `(:use ...)` or `(:import ...)`
    /// clause, and the `:rename` map of a `(:refer-clojure ...)` clause (#871).
    fn add_clause(&mut self, clause: &[SForm]) {
        if clause
            .first()
            .is_some_and(|head| keyword_is(head, "import"))
        {
            clause[1..].iter().for_each(|spec| self.add_import(spec));
            return;
        }
        if clause
            .first()
            .is_some_and(|head| keyword_is(head, "refer-clojure"))
        {
            self.add_renames(clause, "clojure.core");
            self.add_core_excludes(clause);
            return;
        }
        let names_key = match clause.first() {
            Some(head) if keyword_is(head, "require") => "refer",
            Some(head) if keyword_is(head, "use") => "only",
            _ => return,
        };
        for spec in &clause[1..] {
            match spec.node.strip_meta() {
                Form::Vector(items) => self.add_spec(items, names_key),
                Form::Symbol(_) if names_key == "only" => {
                    self.add_spec(std::slice::from_ref(spec), names_key)
                }
                _ => {}
            }
        }
    }
}

impl NamespaceRefers {
    /// The core mappings these clauses make: every `(:refer-clojure :exclude
    /// [..])` name and every `(:refer-clojure :rename {..})` pair (#1147).
    fn build_core_env(&self) -> NsEnv {
        let mut env = NsEnv::default();
        for name in &self.core_excludes {
            env.exclude_core(name);
        }
        for (new, (target, original)) in &self.renames {
            if target == CORE_NS {
                env.rename_core(original, new);
            }
        }
        env
    }
}

/// The names `(ns name clauses...)` refers, or an empty set for other forms.
pub(crate) fn form_refers(f: &SForm) -> NamespaceRefers {
    let mut refers = NamespaceRefers::default();
    let Form::List(items) = f.node.strip_meta() else {
        return refers;
    };
    for clause in items.iter().skip(2) {
        if let Form::List(clause) = clause.node.strip_meta() {
            refers.add_clause(clause);
        }
    }
    refers.core_env = refers.build_core_env();
    refers
}

impl Analyzer<'_> {
    /// Whether operator `op` does not name the core form it spells here: a
    /// local or the current namespace's exclusion or rename shadows it
    /// ([`classify_head`], #1147). The list is then an ordinary call.
    pub(crate) fn shadows_core_operator(&self, op: &Name) -> bool {
        let empty = NsEnv::default();
        let env = self
            .refers
            .get(&self.cur_ns)
            .map_or(&empty, |refers| &refers.core_env);
        let is_local = |name: &str| self.binds_local(name);
        matches!(
            classify_head(op, &is_local, env),
            Head::Local | Head::Namespace
        )
    }

    /// The target namespace and original name that unqualified `name` stands
    /// for through `:rename`, unless a local shadows it.
    fn renamed(&mut self, ns: Option<&str>, name: &str) -> Option<(String, String)> {
        if ns.is_some() {
            return None;
        }
        let renamed = self.refers.get(&self.cur_ns)?.renames.get(name).cloned()?;
        self.resolve(name).is_none().then_some(renamed)
    }

    /// Analyzes a call of `ns/name`, through a `:rename` when one applies.
    ///
    /// # Errors
    ///
    /// As [`Analyzer::resolve_call`].
    pub(crate) fn call_named(
        &mut self,
        ns: Option<&str>,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        match self.renamed(ns, name) {
            Some((target, original)) => self.resolve_call(Some(&target), &original, args, span),
            None => self.resolve_call(ns, name, args, span),
        }
    }

    /// Analyzes the value of symbol `name`, through a `:rename` when one applies.
    ///
    /// # Errors
    ///
    /// As [`Analyzer::analyze_symbol_value`].
    pub(crate) fn symbol_named(&mut self, name: &Name, span: Span) -> Result<Ast, Diagnostic> {
        match self.renamed(name.ns.as_deref(), &name.name) {
            Some((target, original)) => self.analyze_symbol_value(&Some(target), &original, span),
            None => self.analyze_symbol_value(&name.ns, &name.name, span),
        }
    }

    /// The mangled symbol a referred `name` resolves to in the current namespace.
    ///
    /// An explicitly referred name wins over wholesale refers; it resolves only
    /// when its target defines it. Returns `None` when nothing referred matches.
    pub(crate) fn referred(&self, name: &str) -> Option<String> {
        let refers = self.refers.get(&self.cur_ns)?;
        let defined = |sym: &String| self.globals.contains_key(sym) || self.sigs.contains_key(sym);
        if let Some(target) = refers.names.get(name) {
            return Some(mangle(target, name)).filter(defined);
        }
        refers
            .all
            .iter()
            .map(|target| mangle(target, name))
            .find(defined)
    }

    /// The text of an unresolved-name diagnostic of `kind` for `name`, naming
    /// the target namespace when `name` was explicitly referred from it.
    pub(crate) fn unresolved_message(&self, kind: &str, name: &str) -> String {
        let target = self
            .refers
            .get(&self.cur_ns)
            .and_then(|refers| refers.names.get(name));
        match target {
            Some(target) => format!("{kind}: {name} (referido de {target}, que não o define)"),
            None => format!("{kind}: {name}"),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/refers/mod.rs"]
mod tests;

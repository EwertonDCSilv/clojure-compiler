//! First-class Vars and namespace objects of the bootstrap interpreter (#1194).
//!
//! The interpreter keeps its globals in one flat table (see
//! [`crate::namespace`]); this module adds the identities the JVM gives them.
//! [`Registry`] interns one [`Var`] per `ns/name` and one [`Namespace`] per
//! namespace name, so `#'x`, `(var x)`, `resolve`, `ns-resolve`,
//! `requiring-resolve` and `find-ns` return the same object each time, as
//! `identical?` sees on the JVM.
//!
//! A `def` interns its Var, sets the root and merges the name's metadata
//! (`^:dynamic`, a docstring) into `{:ns ns :name name}`; a later `def` or an
//! `alter-var-root` updates the root, so a Var taken before a redefinition
//! sees the new value, and calling a Var calls its root. A Var created by
//! `resolve` takes its root from the table; a `clojure.core` function that
//! only the compiled core defines (#874) resolves to an unbound Var.
//!
//! Resolution follows the JVM's mappings of the current namespace: its own
//! definitions, then its referrals and renames, then `clojure.core`; a
//! qualified symbol goes through the current aliases, and the current
//! namespace's `(:refer-clojure :exclude [..] :rename {..})` hides or renames
//! core names. A core macro the interpreter expands itself, such as `and`,
//! resolves to an unbound `clojure.core` Var marked `:macro true` (#1268).
//! A namespace is known when it is current, is `clojure.core`, or defines a
//! name. A `def` without an init leaves a new Var unbound and keeps the
//! root of a bound one, as on the JVM; thread bindings are in
//! [`crate::dynamic`].

mod introspection;

use crate::{form_to_value, EvalError, Interp, E};

/// The core macros the interpreter evaluates as special forms, besides
/// [`clojure_expand::macros::CORE_MACROS`] and its bootstrap macros.
const INTERPRETED_CORE_MACROS: [&str; 13] = [
    "let",
    "loop",
    "fn",
    "defmacro",
    "defonce",
    "binding",
    "with-bindings",
    "with-local-vars",
    "with-out-str",
    "ns",
    "deftype",
    "defrecord",
    "definterface",
];
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{Namespace, NativeFn, Scope, Value, Var};
use std::collections::HashMap;
use std::rc::Rc;

/// The namespace of the bootstrap core.
const CORE_NS: &str = "clojure.core";

/// The interned Vars and namespace objects of one interpreter.
#[derive(Default)]
pub(crate) struct Registry {
    /// `ns/name` to its Var.
    vars: HashMap<String, Rc<Var>>,
    /// Namespace name to its object.
    namespaces: HashMap<String, Rc<Namespace>>,
}

/// Installs `var?`, `var-get` and `bound?`.
pub(crate) fn install(it: &mut Interp) {
    introspection::install(it);
    let is_var = |args: &[Value]| match args {
        [value] => Ok(Value::Bool(matches!(value.unmeta(), Value::Var(_)))),
        _ => Err("var? requer 1 argumento".to_string()),
    };
    it.define("var?", Value::Native(NativeFn::new("var?", is_var)));
    let var_get = |args: &[Value]| match args {
        [value] => var_value(value),
        _ => Err("var-get requer 1 argumento".to_string()),
    };
    it.define("var-get", Value::Native(NativeFn::new("var-get", var_get)));
    let bound = |args: &[Value]| {
        args.iter()
            .map(|arg| match arg.unmeta() {
                Value::Var(var) => Ok(var.is_bound()),
                other => Err(format!("bound? requer vars, recebeu {}", other.type_name())),
            })
            .try_fold(true, |all, bound| Ok(all && bound?))
            .map(Value::Bool)
    };
    it.define("bound?", Value::Native(NativeFn::new("bound?", bound)));
    install_var_methods(it);
}

/// A method of a Var, such as `.isBound`, over the interpreter's Var.
type VarMethod = fn(&Var) -> Result<Value, String>;

/// Installs the compiled core's metadata and root accessors over the interpreter's Vars (#1266), whose compiled versions read the
/// slots of a runtime host object. `.getRawRoot` of a Var without a root
/// fails, where the JVM returns a `Var$Unbound` object.
fn install_var_methods(it: &mut Interp) {
    let methods: [(&'static str, VarMethod); 5] = [
        ("__cljn-host-ns-0", |var| {
            Ok(if var.name.is_empty() {
                Value::Nil
            } else {
                Value::Namespace(var.namespace.clone())
            })
        }),
        ("__cljn-host-sym-0", |var| {
            Ok(if var.name.is_empty() {
                Value::Nil
            } else {
                Value::symbol(Name::simple(var.name.as_ref()))
            })
        }),
        ("__cljn-host-isBound-0", |var| {
            Ok(Value::Bool(var.is_bound()))
        }),
        ("__cljn-host-hasRoot-0", |var| {
            Ok(Value::Bool(var.root.borrow().is_some()))
        }),
        ("__cljn-host-getRawRoot-0", |var| {
            var.root
                .borrow()
                .clone()
                .ok_or_else(|| format!("getRawRoot: a var {} não tem raiz", var.name))
        }),
    ];
    for (name, method) in methods {
        let call = move |args: &[Value]| match args {
            [value] => match value.unmeta() {
                Value::Var(var) => method(var),
                other => Err(format!(
                    "{name} requer uma var, recebeu {}",
                    other.type_name()
                )),
            },
            _ => Err(format!("{name} requer 1 argumento")),
        };
        it.define(name, Value::Native(NativeFn::new(name, call)));
    }
}

/// Adds `:macro true` to the metadata of `var` unless it has it.
fn mark_macro(var: &Var) {
    let flag = (Value::keyword(Name::simple("macro")), Value::Bool(true));
    let mut entries = map_entries(&var.meta.borrow());
    if !entries.contains(&flag) {
        entries.push(flag);
        *var.meta.borrow_mut() = Value::Map(clojure_value::PMap::from_pairs(entries));
    }
}

/// The value the Var `value` holds now, its thread binding or its root, for
/// `var-get`, `deref` and a call of the Var.
///
/// # Errors
///
/// Fails for a value that is not a Var, and for an unbound Var.
pub(crate) fn var_value(value: &Value) -> Result<Value, String> {
    let Value::Var(var) = value.unmeta() else {
        return Err(format!("esperava var, recebeu {}", value.type_name()));
    };
    var.value()
        .ok_or_else(|| format!("Var {} is unbound.", var.qualified_name()))
}

impl Interp {
    /// The namespace object named `name`, created on first use.
    pub(crate) fn namespace_object(&mut self, name: &str) -> Rc<Namespace> {
        let namespaces = &mut self.vars.namespaces;
        Rc::clone(
            namespaces
                .entry(name.to_string())
                .or_insert_with(|| Rc::new(Namespace { name: name.into() })),
        )
    }

    /// The Var `ns/name`, created on first use with the table's value as
    /// its root.
    pub(crate) fn intern_var(&mut self, ns: &str, name: &str) -> Rc<Var> {
        let key = format!("{ns}/{name}");
        if let Some(var) = self.vars.vars.get(&key) {
            return Rc::clone(var);
        }
        let root = self.globals.get(&key).cloned();
        let var = Rc::new(Var::new(self.namespace_object(ns), name, root));
        self.vars.vars.insert(key, Rc::clone(&var));
        var
    }

    /// Makes `value` the root of the Var `qualified`, when it exists.
    pub(crate) fn sync_var_root(&self, qualified: &str, value: &Value) {
        if let Some(var) = self.vars.vars.get(qualified) {
            *var.root.borrow_mut() = Some(value.clone());
        }
    }

    /// Interns the Var a `def` of `target` defines in the current namespace
    /// and merges the target symbol's metadata, and `doc` when given, into
    /// the Var's metadata.
    pub(crate) fn define_var(&mut self, target: &SForm, name: &str, doc: Option<&str>) -> Rc<Var> {
        let ns = self.current_ns.clone();
        let var = self.intern_var(&ns, name);
        let mut entries = map_entries(&var.meta.borrow());
        let symbol_meta = form_to_value(target).meta();
        entries.extend(map_entries(&symbol_meta));
        if let Some(doc) = doc {
            entries.push((Value::keyword(Name::simple("doc")), Value::str(doc)));
        }
        *var.meta.borrow_mut() = Value::Map(clojure_value::PMap::from_pairs(dedup_keys(entries)));
        var
    }

    /// Whether namespace `ns` defines `name`: in the table, as a Var (an
    /// unbound `def`), or, for `clojure.core`, in the bootstrap or the
    /// compiled core.
    fn defines(&self, ns: &str, name: &str) -> bool {
        let key = format!("{ns}/{name}");
        self.globals.contains_key(&key)
            || self.vars.vars.contains_key(&key)
            || (ns == CORE_NS && self.compiled_core.contains(name))
    }

    /// The Var `symbol` names in namespace `ns`, as `ns-resolve` finds it:
    /// a qualified symbol through the current aliases, else a definition of
    /// `ns`, the names `ns` refers and its core renames, then `clojure.core`
    /// unless `ns` excludes it.
    pub(crate) fn resolve_var_in(&mut self, ns: &str, symbol: &Name) -> Option<Rc<Var>> {
        if let Some(qualifier) = symbol.ns.as_deref() {
            let target = self
                .aliases
                .get(qualifier)
                .map_or(qualifier, String::as_str);
            let target = target.to_string();
            if self.defines(&target, &symbol.name) {
                return Some(self.intern_var(&target, &symbol.name));
            }
            return (target == CORE_NS)
                .then(|| self.core_macro_var(&symbol.name))
                .flatten();
        }
        if self.defines(ns, &symbol.name) {
            return Some(self.intern_var(ns, &symbol.name));
        }
        let referrals = self.referrals_of(ns);
        if referrals.is_some_and(|r| r.unmapped.contains(&symbol.name)) {
            return None;
        }
        let referred = referrals.and_then(|r| {
            r.targets(&symbol.name)
                .find(|target| self.globals.contains_key(target))
        });
        if let Some((target_ns, name)) = referred.as_deref().and_then(|t| t.split_once('/')) {
            return Some(self.intern_var(target_ns, name));
        }
        if referrals.is_some_and(|r| r.core.shadows_core(&symbol.name)) {
            return None;
        }
        if self.defines(CORE_NS, &symbol.name) {
            return Some(self.intern_var(CORE_NS, &symbol.name));
        }
        self.core_macro_var(&symbol.name)
    }

    /// The Var `clojure.core/name` of core macro `name`, with `:macro true`
    /// in its metadata, or `None` when `name` is not a core macro (#1268).
    /// The interpreter expands these macros itself, so the Var is unbound,
    /// where the JVM's root is the macro function.
    fn core_macro_var(&mut self, name: &str) -> Option<Rc<Var>> {
        let macro_name = clojure_expand::macros::CORE_MACROS.contains(&name)
            || INTERPRETED_CORE_MACROS.contains(&name)
            || self.macros.contains(name);
        if !macro_name {
            return None;
        }
        let var = self.intern_var(CORE_NS, name);
        mark_macro(&var);
        Some(var)
    }

    /// `(.setMacro v)`, which host interop lowers to
    /// `(__cljn-host-setMacro-0 v)`: marks Var `v` `:macro true` and makes
    /// its root function, which takes `&form` and `&env` first, the macro of
    /// its qualified and simple names, as `defmacro` does (#1269). Returns
    /// nil. An unbound Var is only marked.
    ///
    /// # Errors
    ///
    /// An arity error, a receiver that is not a Var, or the failure of the
    /// argument.
    pub(crate) fn sf_set_macro(
        &mut self,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let [receiver] = args else {
            return Err(EvalError::at("setMacro requer 1 argumento", span).into());
        };
        let value = self.eval(receiver, env)?;
        let Value::Var(var) = value.unmeta() else {
            let kind = value.type_name();
            return Err(
                EvalError::at(format!("setMacro requer uma var, recebeu {kind}"), span).into(),
            );
        };
        mark_macro(var);
        if let Some(function) = var.root.borrow().clone() {
            self.define_macro(
                format!("{}/{}", var.namespace.name, var.name),
                function.clone(),
            );
            self.define_macro(var.name.to_string(), function);
        }
        Ok(Value::Nil)
    }

    /// The qualified name of the unbound Var a `def` without an init
    /// interned for `symbol`, in its namespace or alias, else the current
    /// one.
    pub(crate) fn unbound_var(&self, symbol: &Name) -> Option<String> {
        let ns = symbol.ns.as_deref().unwrap_or(&self.current_ns);
        let ns = self.aliases.get(ns).map_or(ns, String::as_str);
        let var = self.vars.vars.get(&format!("{ns}/{}", symbol.name))?;
        (!var.is_bound()).then(|| var.qualified_name())
    }

    /// The Var `symbol` names in the current namespace.
    pub(crate) fn resolve_var(&mut self, symbol: &Name) -> Option<Rc<Var>> {
        let ns = self.current_ns.clone();
        self.resolve_var_in(&ns, symbol)
    }

    /// The Var `symbol` names in the namespace of the code being evaluated:
    /// the namespace a calling function was defined in, else the current
    /// one. `var`, `binding` and `set!` resolve here, as the JVM resolves
    /// them when it compiles the form, so a macro of `c.d` that binds
    /// `c.d/*line*` works while another namespace is expanding (#1257).
    pub(crate) fn resolve_code_var(&mut self, symbol: &Name) -> Option<Rc<Var>> {
        let ns = self.code_ns().to_owned();
        self.resolve_var_in(&ns, symbol)
    }

    /// Whether the namespace `name` is known: current, the core, or one that
    /// defines a name.
    pub(crate) fn known_namespace(&self, name: &str) -> bool {
        let prefix = format!("{name}/");
        name == self.current_ns
            || name == CORE_NS
            || self.vars.namespaces.contains_key(name)
            || self.globals.keys().any(|key| key.starts_with(&prefix))
    }

    /// The namespace object `name` names, when the namespace is known.
    pub(crate) fn find_namespace(&mut self, name: &str) -> Option<Rc<Namespace>> {
        self.known_namespace(name)
            .then(|| self.namespace_object(name))
    }

    /// `(var x)` and `#'x`: the Var `x` names in the code's namespace
    /// ([`Interp::resolve_code_var`]).
    ///
    /// # Errors
    ///
    /// Fails for an argument that is not a symbol, and for a symbol that
    /// names no Var.
    pub(crate) fn sf_var(&mut self, args: &[SForm], span: Span) -> E {
        let Some(Form::Symbol(symbol)) = args.first().map(|f| f.node.strip_meta()) else {
            return Err(EvalError::at("var requer símbolo", span).into());
        };
        self.resolve_code_var(symbol)
            .map(Value::Var)
            .ok_or_else(|| EvalError::at(format!("var não encontrada: {symbol}"), span).into())
    }

    /// `(alter-var-root v f & args)`: makes `(apply f root args)` the root
    /// of Var `v` and of its table entries, and returns it. The root of an
    /// unbound Var is passed as nil, where the JVM passes its `Unbound`
    /// placeholder.
    ///
    /// # Errors
    ///
    /// Fails for a first argument that is not a Var, and with the failure
    /// of `f`.
    pub(crate) fn sf_alter_var_root(
        &mut self,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let [var, function, rest @ ..] = args else {
            return Err(EvalError::at("alter-var-root requer var e função", span).into());
        };
        let var = self.eval(var, env)?;
        let function = self.eval(function, env)?;
        let Value::Var(var) = var.unmeta().clone() else {
            return Err(EvalError::at("alter-var-root requer var", span).into());
        };
        let root = var.root.borrow().clone().unwrap_or(Value::Nil);
        let mut call_args = vec![root];
        for arg in rest {
            call_args.push(self.eval(arg, env)?);
        }
        let value = self.invoke_pub(&function, call_args)?;
        self.replace_root(&var, &value);
        Ok(value)
    }

    /// Makes `value` the root of `var`, its qualified table entry, and its
    /// simple entry when that entry still holds the old root. The entries of
    /// an anonymous Var, and of one with a thread binding, stay unchanged.
    fn replace_root(&mut self, var: &Var, value: &Value) {
        let old = var.root.replace(Some(value.clone()));
        if var.is_anonymous() || var.is_thread_bound() {
            return;
        }
        let simple = var.name.to_string();
        if old.is_some() && self.globals.get(&simple) == old.as_ref() {
            self.globals.insert(simple, value.clone());
        }
        self.globals.insert(var.qualified_name(), value.clone());
    }
}

/// The entries of `map`, or none when it is not a map.
fn map_entries(map: &Value) -> Vec<(Value, Value)> {
    match map.unmeta() {
        Value::Map(entries) => entries.to_vec(),
        _ => Vec::new(),
    }
}

/// `entries` with only the last entry of each key, in first-key order.
fn dedup_keys(entries: Vec<(Value, Value)>) -> Vec<(Value, Value)> {
    let mut result: Vec<(Value, Value)> = Vec::new();
    for (key, value) in entries {
        match result.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => result.push((key, value)),
        }
    }
    result
}

#[cfg(test)]
#[path = "../tests/unit/vars/mod.rs"]
mod tests;

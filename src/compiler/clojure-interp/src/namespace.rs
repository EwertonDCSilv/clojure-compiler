//! Current-namespace state of the bootstrap interpreter (`*ns*`, issue #256).
//!
//! `ns` forms and the CLI's macro expander set the current namespace. As on the
//! JVM, the expander makes `*ns*` name the namespace being compiled while a macro
//! expands, so a macro such as `io.pedestal.log/debug` sees its caller.
//! `*ns*` holds the interned namespace object, whose name `ns-name` returns.
//!
//! An `ns` form also records its `(:require [lib :as alias])` aliases (#429).
//! Globals stay in one flat table; a definition is stored under its simple
//! name and under `ns/name` (#1193), the library functions the interpreter
//! provides by qualified name (`clojure.string/join`) under that name, and a
//! qualified symbol resolves through the alias or the full namespace before
//! falling back to its simple name. A class qualifier such as `Math` never
//! falls back (#870): the host members the interpreter provides are stored
//! under their `Class/member` names. An unqualified reference resolves in the
//! namespace of the code that holds it ([`crate::code_ns`], #1197).
//!
//! The `ns` form's `:refer` lists, `:refer :all`, `(:use lib)` and
//! `(:use [lib :only (names)])` are recorded as [`Referrals`] (#1124): an
//! unqualified symbol its namespace does not define resolves to the
//! referred `lib/name` entry, so `(:require [clojure.string :refer [join]])`
//! makes `join` reach the interpreter's `clojure.string/join`.
//!
//! Its `(:import ...)` clauses make the short names of their classes resolve
//! to the registered host classes in interop calls (#1235, see
//! [`crate::host_interop`]).
//!
//! A `require` call outside the `ns` form (#1233) adds the aliases and
//! referrals of its libspecs to those of the current namespace; one that
//! names an unknown namespace throws `java.io.FileNotFoundException` (#1288).

use crate::exceptions::exception;
use crate::{Control, EvalError, Interp, E};
use clojure_expand::namespace_decl::{
    check_alias, core_refers, declared_aliases, libspec, libspecs, short_class_name, Clause,
    Libspec,
};
use clojure_expand::NsEnv;
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{Scope, Value};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The namespace of the bootstrap core.
pub(crate) const CORE_NS: &str = "clojure.core";

impl Interp {
    /// Makes `ns` the current namespace and binds `*ns*` to its object.
    ///
    /// `str`, `name` of `ns-name` and printing give the name as on the JVM.
    pub fn set_namespace(&mut self, ns: &str) {
        self.current_ns = ns.to_string();
        self.enter_code_ns(ns);
        let namespace = self.namespace_object(ns);
        self.define("*ns*", Value::Namespace(namespace));
    }

    /// Evaluates an `ns` form's arguments: the name and its require aliases,
    /// then loads the required namespaces a declared source root holds.
    ///
    /// # Errors
    ///
    /// Returns the failure of loading a required namespace.
    pub(crate) fn enter_namespace(&mut self, args: &[SForm]) -> Result<(), EvalError> {
        let specs = libspecs(args.get(1..).unwrap_or_default());
        let aliases = declared_aliases(&specs).map_err(EvalError::new)?;
        if let Some(Form::Symbol(n)) = args.first().map(|f| f.node.strip_meta()) {
            let ns = n.name.clone();
            self.set_namespace(&ns);
            self.follow_ns_form();
        }
        self.aliases = aliases;
        let clauses = args.get(1..).unwrap_or_default();
        self.referrals = Referrals {
            core: core_refers(clauses).env(),
            imports: imports(clauses),
            ..Referrals::default()
        };
        specs.iter().for_each(|spec| self.referrals.add(spec));
        self.record_referrals();
        self.load_libs(&specs)
    }

    /// `(require spec...)`: evaluates each libspec and adds its `:as` alias
    /// and its `:refer` names to the current namespace, as an `ns` form's
    /// `:require` clause records them. Returns nil.
    ///
    /// A namespace that a declared source root holds is loaded once (see
    /// [`crate::loader`]). With source roots declared, naming one that has no
    /// file, is not loaded and defines no name the interpreter provides
    /// throws the JVM's
    /// `java.io.FileNotFoundException` `Could not locate ...` (#1288). Flags
    /// such as `:reload` and prefix lists are ignored.
    ///
    /// # Errors
    ///
    /// Returns the failure of an argument, an error for a libspec that has
    /// no source form, such as a function, or the exception of an unknown
    /// namespace.
    pub(crate) fn sf_require(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        for arg in args {
            let value = self.eval(arg, env)?;
            let spec = self.form_of(&value, span)?;
            let Some(spec) = libspec(&spec, Clause::Require) else {
                continue;
            };
            if let Some(alias) = spec.first_alias() {
                check_alias(&self.aliases, alias, &spec.lib)
                    .map_err(|message| EvalError::at(message, span))?;
                self.aliases.insert(alias.to_owned(), spec.lib.clone());
            }
            self.referrals.add(&spec);
            self.record_referrals();
            self.load_libs(std::slice::from_ref(&spec))?;
            if self.is_missing_namespace(&spec.lib) {
                return Err(Control::Thrown(missing_namespace(&spec.lib), Some(span)));
            }
        }
        Ok(Value::Nil)
    }

    /// `(alias alias-sym ns-sym)`: makes `alias-sym` an alias of `ns-sym` in
    /// the current namespace, as a `:require ... :as` does, and returns nil.
    ///
    /// # Errors
    ///
    /// Returns an arity error, an error for an argument that is not a
    /// symbol, or the failure of an argument.
    pub(crate) fn sf_alias(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [alias, namespace] = args else {
            return Err(EvalError::at("alias requer 2 argumentos", span).into());
        };
        let (alias, namespace) = (self.eval(alias, env)?, self.eval(namespace, env)?);
        let (Value::Symbol(alias), Value::Symbol(namespace)) = (alias.unmeta(), namespace.unmeta())
        else {
            return Err(EvalError::at("alias requer dois símbolos", span).into());
        };
        let namespace = namespace.to_string();
        check_alias(&self.aliases, &alias.name, &namespace)
            .map_err(|message| EvalError::at(message, span))?;
        self.aliases.insert(alias.name.clone(), namespace);
        Ok(Value::Nil)
    }

    /// Makes `alias` name namespace `ns` in the current namespace, as a
    /// top-level `(alias 'alias 'ns)` call of the compiled file does for
    /// its later forms, macro bodies included (#1255).
    pub fn declare_alias(&mut self, alias: &str, ns: &str) {
        self.aliases.insert(alias.to_owned(), ns.to_owned());
    }

    /// Declares the record or type `name` that a top-level `defrecord` or
    /// `deftype` of the current namespace defines: like an `:import`, `name`
    /// then stands for the class `<ns>.<name>`, the namespace's hyphens
    /// munged to underscores as on the JVM, for `resolve`, `class?` and
    /// `instance?` (#1258). The record itself is not built here.
    pub fn declare_type_class(&mut self, name: &str) {
        let class = self.type_class_name(name);
        self.declare_class(name, class);
    }

    /// The class `<ns>.<name>` of type `name` of the current namespace.
    pub(crate) fn type_class_name(&self, name: &str) -> String {
        format!("{}.{name}", self.current_ns.replace('-', "_"))
    }

    /// Declares the fully qualified `class` an `:import` of the current
    /// namespace names, so its short name stands for it in `resolve`,
    /// `class?` and `instance?`, as [`Interp::declare_type_class`] does for a
    /// record (#1259).
    pub fn declare_import(&mut self, class: &str) {
        self.declare_class(short_class_name(class), class.to_owned());
    }

    /// Makes `short` stand for `class` in the current namespace; declaring
    /// the same class again changes nothing.
    fn declare_class(&mut self, short: &str, class: String) {
        self.referrals.unmapped.remove(short);
        if self.referrals.imports.get(short) != Some(&class) {
            self.referrals.imports.insert(short.to_owned(), class);
            self.record_referrals();
        }
    }

    /// Records every unqualified global of the loaded bootstrap core also under
    /// `clojure.core/<name>`.
    ///
    /// INVARIANT: a qualified `clojure.core/x`, which syntax-quote output names,
    /// always denotes the core binding. A namespace that excludes `list` and
    /// defines its own replaces only the unqualified entry of the flat table
    /// (ADR-0028 G2, #982). Core functions resolve their unqualified
    /// references through the qualified entries, as [`crate::code_ns`]
    /// describes (#1197).
    pub(crate) fn record_core_globals(&mut self) {
        let core: Vec<(String, Value)> = self
            .globals
            .iter()
            .filter(|(name, _)| !name.contains('/'))
            .map(|(name, value)| (format!("{CORE_NS}/{name}"), value.clone()))
            .collect();
        self.globals.extend(core);
    }

    /// Stores the definition `name` of the current namespace under its
    /// simple name and under `ns/name`, so a qualified or aliased reference
    /// reaches it after another namespace defines the same simple name.
    pub(crate) fn store_definition(&mut self, name: String, value: Value) {
        let qualified = format!("{}/{name}", self.current_ns);
        self.sync_var_root(&qualified, &value);
        self.globals.insert(qualified, value.clone());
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
        self.global_entry(ns, &n.name)
    }

    /// The global `n` names: an unqualified name through the code namespace
    /// ([`Interp::unqualified_global`]), a qualified one by its entry, else
    /// by its simple name unless its qualifier names a Java class. `Math/pow`
    /// never resolves to a `pow` of the namespace, which may call `Math/pow`
    /// itself (#870).
    pub(crate) fn global(&self, n: &Name) -> Option<&Value> {
        if n.ns.is_none() {
            return self.unqualified_global(&n.name);
        }
        self.qualified_global(n).or_else(|| {
            let class = n.ns.as_deref().is_some_and(|q| self.names_class(q));
            (!class).then(|| self.globals.get(&n.name)).flatten()
        })
    }

    /// Whether `qualifier` is a class name rather than a namespace or an alias:
    /// its last segment is capitalized, as `Math` and `java.lang.Math`.
    pub(crate) fn names_class(&self, qualifier: &str) -> bool {
        let last = qualifier.rsplit('.').next().unwrap_or(qualifier);
        !self.aliases.contains_key(qualifier) && last.starts_with(|c: char| c.is_ascii_uppercase())
    }
}

/// The short names the `(:import ...)` clauses among `clauses` make
/// resolvable, each to its fully qualified class.
fn imports(clauses: &[SForm]) -> HashMap<String, String> {
    clojure_expand::namespace_decl::ns_imports(clauses)
        .into_iter()
        .map(|class| (short_class_name(&class).to_owned(), class))
        .collect()
}

/// Names an `ns` form refers from other namespaces: by name, under a
/// `:rename` name, or every name of a namespace.
#[derive(Clone, Default)]
pub(crate) struct Referrals {
    /// Names explicitly removed from the namespace mapping.
    pub(crate) unmapped: HashSet<String>,
    /// Referred name to its namespace and its name there.
    names: HashMap<String, (String, String)>,
    /// Namespaces referred with `:refer :all` or a `:use` without `:only`.
    all: Vec<String>,
    /// Per-library names omitted from wholesale referrals.
    omitted: HashMap<String, Vec<String>>,
    /// The `(:refer-clojure ...)` exclusions and renames (#1194).
    pub(crate) core: NsEnv,
    /// Short class name to the fully qualified class an `:import` names (#1235).
    pub(crate) imports: HashMap<String, String>,
}

impl Referrals {
    /// Records the referrals of one parsed libspec.
    pub(crate) fn add(&mut self, spec: &Libspec) {
        for name in spec.refers.referred() {
            self.unmapped.remove(&name);
            self.names.insert(name.clone(), (spec.lib.clone(), name));
        }
        for (original, new) in spec.refers.renamed() {
            self.unmapped.remove(new);
            self.names
                .insert(new.clone(), (spec.lib.clone(), original.clone()));
        }
        if spec.refers.all {
            self.all.push(spec.lib.clone());
            self.omitted
                .entry(spec.lib.clone())
                .or_default()
                .extend(spec.refers.omitted().cloned());
        }
    }

    /// Whether a namespace's public names are referred wholesale.
    pub(crate) fn refers_wholesale(&self, namespace: &str) -> bool {
        self.all.iter().any(|target| target == namespace)
    }

    /// The unqualified spellings selected explicitly by a libspec or core rename.
    pub(crate) fn explicit_names(&self) -> impl Iterator<Item = &String> {
        self.names.keys().chain(self.core.renamed_names())
    }

    /// The qualified names `ns/name` that the unqualified `name` may stand
    /// for, the one referred or renamed by name first, then a `clojure.core`
    /// name that `(:refer-clojure :rename ...)` maps it to.
    pub(crate) fn targets<'r>(&'r self, name: &'r str) -> impl Iterator<Item = String> + 'r {
        let core = self
            .core
            .renamed_core(name)
            .map(|original| format!("{CORE_NS}/{original}"));
        self.names
            .get(name)
            .map(|(ns, original)| format!("{ns}/{original}"))
            .into_iter()
            .chain(self.all.iter().filter_map(move |ns| {
                let omitted = self
                    .omitted
                    .get(ns)
                    .is_some_and(|names| names.iter().any(|n| n == name));
                (!omitted).then(|| format!("{ns}/{name}"))
            }))
            .chain(core)
    }
}

/// The `java.io.FileNotFoundException` the JVM throws when `require` finds
/// no source for namespace `lib`, with its `Could not locate ...` message and,
/// as `RT.load` adds it, the dashes hint when the path has an underscore.
fn missing_namespace(lib: &str) -> Value {
    let path = lib.replace('.', "/").replace('-', "_");
    let hint = if path.contains('_') {
        " Please check that namespaces with dashes use underscores in the Clojure file name."
    } else {
        ""
    };
    let message = format!(
        "Could not locate {path}__init.class, {path}.clj or {path}.cljc on classpath.{hint}"
    );
    exception(
        "java.io.FileNotFoundException",
        Some(&message),
        Value::Nil,
        Value::Nil,
    )
}

#[cfg(test)]
#[path = "../tests/unit/namespace/mod.rs"]
mod tests;

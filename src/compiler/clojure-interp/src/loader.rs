//! Source loading of required namespaces for `clojure-native run` (#1193).
//!
//! An embedder that declares source roots with
//! [`Interp::declare_source_roots`] makes `ns` and `require` load each
//! required namespace from the first root holding `lib/path.clj` or
//! `lib/path.cljc`, as the JVM's class path does: `app.text-util` is
//! `app/text_util.clj`. A namespace loads once, and is marked loaded before
//! its forms run, so a cyclic require does not recurse. A namespace without a
//! file that defines a name the interpreter provides, such as
//! `clojure.string`, is not loaded and is not an error; any other throws the
//! JVM's `FileNotFoundException` (#1288). Without roots nothing loads and
//! nothing is missing. The build's macro interpreters get the build's roots once it has
//! loaded the program, with the namespaces it loaded itself marked loaded
//! ([`Interp::mark_namespaces_loaded`]), so a macro body's `require` of
//! another namespace loads it (#1246).
//!
//! The compiler's embedded namespaces, which an embedder declares with
//! [`Interp::declare_builtin_namespaces`], load the same way and ahead of the
//! roots, as the build resolves them (ADR-0013 §8, #1236), and also on a
//! qualified reference such as `clojure.edn/read-string`: `clojure.set`,
//! `clojure.test` and the other `src/stdlib/` sources run in the interpreter
//! instead of interpreter copies. A definition of a name the interpreter
//! already defines in that namespace is skipped, so its own
//! `clojure.string/join` or `clojure.walk/postwalk` stays and the embedded
//! source only adds the rest.
//!
//! [`Interp::eval_file`] reads a file with its static `ns` aliases, so an
//! auto-resolved keyword such as `::t/kind` resolves, flattens its prefix
//! lists as the build does ([`clojure_expand::prefix_lists`]), and qualifies each
//! top-level form's aliased symbols with the aliases in effect before it
//! runs: `str/upper-case` in a function of `app.text` becomes
//! `clojure.string/upper-case`, since the interpreter resolves a function's
//! symbols when it is called, with the caller's aliases. Quoted forms keep
//! their symbols. Loading saves and restores the requiring namespace, its
//! aliases and its referrals.

use crate::core_tranche::defined_name;
use crate::{EvalError, Interp};
use clojure_expand::namespace_decl::Libspec;
use clojure_reader::Resolver;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

/// The source roots, the embedded namespaces and the namespaces loaded.
#[derive(Default)]
pub(crate) struct SourceLoader {
    /// Directories searched in order.
    pub(crate) roots: Vec<PathBuf>,
    /// The build's resource directories, which `io/resource` searches
    /// before `roots` (#1228).
    pub(crate) resources: Vec<PathBuf>,
    /// The compiler's embedded namespaces, name to source (#1236).
    builtins: Rc<HashMap<&'static str, &'static str>>,
    /// Namespaces already loaded or being loaded, or that the embedder
    /// loads itself ([`Interp::mark_namespaces_loaded`]).
    loaded: HashSet<String>,
    /// The data reader Vars of the roots' `data_readers` files (#1246).
    pub(crate) data_readers: Rc<crate::data_readers::DataReaderVars>,
}

/// File extensions of a namespace's source, in search order.
const EXTENSIONS: [&str; 2] = ["clj", "cljc"];

impl Interp {
    /// Makes `ns` and `require` load required namespaces from `roots`,
    /// first root first, and `io/resource` search them after the resource
    /// roots, as the JVM classpath holds the source directories (#1228).
    pub fn declare_source_roots(&mut self, roots: Vec<PathBuf>) {
        self.loader.roots = roots;
        self.install_resource_lookup();
    }

    /// Makes `ns` and `require` treat each of `libs` as loaded, as the
    /// build marks the namespaces it loads itself, so a macro body that
    /// requires one does not load it again (#1246).
    pub fn mark_namespaces_loaded(&mut self, libs: impl IntoIterator<Item = String>) {
        self.loader.loaded.extend(libs);
    }

    /// Makes `ns` and `require` load the compiler's embedded namespaces,
    /// `sources` by name, ahead of any source root, as the build resolves
    /// them (ADR-0013 §8, #1236), and a qualified reference to one load it.
    pub fn declare_builtin_namespaces(&mut self, sources: Rc<HashMap<&'static str, &'static str>>) {
        self.loader.builtins = sources;
    }

    /// Reads `text`, the source file `name`, with its static `ns` aliases
    /// and evaluates its forms in order, returning the last value.
    ///
    /// # Errors
    ///
    /// Returns the first read error, prefixed by `name`, or the first
    /// evaluation failure.
    pub fn eval_file(&mut self, name: &str, text: &str) -> Result<Value, EvalError> {
        self.eval_file_keeping(name, text, &HashSet::new())
    }

    /// Evaluates `text`, the source `name`, as [`Interp::eval_file`], except
    /// the top-level definitions of the names in `kept`, which keep their
    /// current values.
    fn eval_file_keeping(
        &mut self,
        name: &str,
        text: &str,
        kept: &HashSet<String>,
    ) -> Result<Value, EvalError> {
        self.with_source_binding(name, |it| it.eval_file_forms(name, text, kept))
    }

    /// Reads and evaluates the source forms while the source name is bound.
    fn eval_file_forms(
        &mut self,
        name: &str,
        text: &str,
        kept: &HashSet<String>,
    ) -> Result<Value, EvalError> {
        let resolver = Resolver::new(self.current_ns.clone()).with_clojure_core();
        let file = self.read_file_forms(name, text, &resolver)?;
        let mut last = Value::Nil;
        let replaced = |form: &SForm| defined_name(form).is_some_and(|name| kept.contains(name));
        for (index, form) in file.forms.iter().enumerate() {
            if replaced(form) {
                continue;
            }
            let form = self.resolved_form(&file, index, (name, text, &resolver))?;
            last = self.eval_top(&qualify_aliases(&form, &self.aliases))?;
        }
        Ok(last)
    }

    /// Loads the namespace of each of `specs` that a source root holds and
    /// that has not been loaded yet.
    ///
    /// # Errors
    ///
    /// Returns the failure to read or evaluate a namespace's file.
    pub(crate) fn load_libs(&mut self, specs: &[Libspec]) -> Result<(), EvalError> {
        for spec in specs {
            self.load_namespace(&spec.lib)?;
        }
        Ok(())
    }

    /// Loads namespace `lib` unless it is loaded or has no source; returns
    /// whether it loaded. The definitions of names the interpreter already
    /// defines in `lib`, such as its own `clojure.string/join`, are skipped,
    /// so an embedded namespace only adds the names the interpreter lacks.
    ///
    /// # Errors
    ///
    /// Returns the failure to read or evaluate the namespace's source.
    pub(crate) fn load_namespace(&mut self, lib: &str) -> Result<bool, EvalError> {
        if self.loader.loaded.contains(lib) {
            return Ok(false);
        }
        let Some((name, text)) = self.lib_source(lib)? else {
            return Ok(false);
        };
        self.loader.loaded.insert(lib.to_owned());
        let kept = self.names_defined_in(lib);
        self.load_source(&name, &text, &kept)?;
        Ok(true)
    }

    /// Whether a `require` of `lib` finds no namespace (#1288): source roots
    /// are declared, yet `lib` was not loaded, is not embedded and defines no
    /// name. Without roots nothing loads, so no namespace is missing.
    pub(crate) fn is_missing_namespace(&self, lib: &str) -> bool {
        !self.loader.roots.is_empty()
            && !self.loader.loaded.contains(lib)
            && !self.is_builtin_namespace(lib)
            && !self.known_namespace(lib)
    }

    /// Whether `lib` is one of the compiler's embedded namespaces.
    pub(crate) fn is_builtin_namespace(&self, lib: &str) -> bool {
        self.loader.builtins.contains_key(lib)
    }

    /// The names the interpreter defines as `lib/name`.
    fn names_defined_in(&self, lib: &str) -> HashSet<String> {
        let prefix = format!("{lib}/");
        self.globals
            .keys()
            .filter_map(|key| key.strip_prefix(&prefix))
            .map(str::to_owned)
            .collect()
    }

    /// The name and text of the source of namespace `lib`: its embedded
    /// source, else its file in the first source root that holds one, or
    /// `None`.
    ///
    /// # Errors
    ///
    /// Returns the failure to read the file.
    fn lib_source(&self, lib: &str) -> Result<Option<(String, String)>, EvalError> {
        if let Some(text) = self.loader.builtins.get(lib) {
            return Ok(Some((format!("<{lib}>"), (*text).to_owned())));
        }
        let Some(path) = lib_file(&self.loader.roots, lib) else {
            return Ok(None);
        };
        let name = path.display().to_string();
        let text = std::fs::read_to_string(&path)
            .map_err(|error| EvalError::new(format!("{name}: não foi possível ler: {error}")))?;
        Ok(Some((name, text)))
    }

    /// Evaluates `text`, the source `name`, except the definitions of
    /// `kept`, then restores the current namespace, its aliases and its
    /// referrals.
    fn load_source(
        &mut self,
        name: &str,
        text: &str,
        kept: &HashSet<String>,
    ) -> Result<(), EvalError> {
        let namespace = self.current_ns.clone();
        let aliases = std::mem::take(&mut self.aliases);
        let referrals = std::mem::take(&mut self.referrals);
        let result = self.as_top_level(|it| it.eval_file_keeping(name, text, kept));
        self.set_namespace(&namespace);
        self.aliases = aliases;
        self.referrals = referrals;
        result.map(drop)
    }
}

impl Interp {
    /// Evaluates the top-level `form` of a file read elsewhere, with its
    /// symbols' alias qualifiers replaced by the current namespace's
    /// aliases first, as [`Interp::eval_file`] does: a macro body of the
    /// build then expands `c/and` after `(alias 'c 'clojure.core)` (#1255).
    ///
    /// # Errors
    ///
    /// Returns the evaluation failure, as [`Interp::eval_top`].
    pub fn eval_top_with_aliases(&mut self, form: &SForm) -> Result<Value, EvalError> {
        let form = qualify_aliases(form, &self.aliases);
        self.eval_top(&form)
    }
}

/// `form` with each symbol whose qualifier is a key of `aliases` qualified
/// by its namespace instead, outside `quote` forms.
pub(crate) fn qualify_aliases(form: &SForm, aliases: &HashMap<String, String>) -> SForm {
    let each = |forms: &[SForm]| -> Vec<SForm> {
        forms.iter().map(|f| qualify_aliases(f, aliases)).collect()
    };
    let node = match &form.node {
        Form::Symbol(name) => Form::Symbol(qualified(name, aliases)),
        Form::List(items) if is_quote(items) => return form.clone(),
        Form::List(items) => Form::List(each(items)),
        Form::Vector(items) => Form::Vector(each(items)),
        Form::Set(items) => Form::Set(each(items)),
        Form::Map(entries) => Form::Map(
            entries
                .iter()
                .map(|(k, v)| (qualify_aliases(k, aliases), qualify_aliases(v, aliases)))
                .collect(),
        ),
        Form::Meta { meta, form: inner } => Form::Meta {
            meta: meta.clone(),
            form: Box::new(qualify_aliases(inner, aliases)),
        },
        other => other.clone(),
    };
    SForm::new(node, form.span)
}

/// `name` with an aliased qualifier replaced by its namespace.
fn qualified(name: &Name, aliases: &HashMap<String, String>) -> Name {
    match name.ns.as_deref().and_then(|alias| aliases.get(alias)) {
        Some(namespace) => Name::qualified(namespace, &name.name),
        None => name.clone(),
    }
}

/// Whether `items` is a `(quote x)` form.
fn is_quote(items: &[SForm]) -> bool {
    matches!(items.first().map(|f| &f.node), Some(Form::Symbol(n)) if n.ns.is_none() && n.name == "quote")
}

/// The source file of namespace `lib` in the first of `roots` that holds
/// one, or `None`.
pub(crate) fn lib_file(roots: &[PathBuf], lib: &str) -> Option<PathBuf> {
    let relative = lib_path(lib);
    roots.iter().find_map(|root| {
        EXTENSIONS
            .iter()
            .map(|extension| root.join(&relative).with_extension(extension))
            .find(|path| path.is_file())
    })
}

/// The path of namespace `lib` relative to a root, without extension:
/// segments become directories and `-` becomes `_`.
fn lib_path(lib: &str) -> PathBuf {
    lib.split('.')
        .map(|segment| segment.replace('-', "_"))
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/loader/mod.rs"]
mod tests;

//! Source loading of required namespaces for `clojure-native run` (#1193).
//!
//! An embedder that declares source roots with
//! [`Interp::declare_source_roots`] makes `ns` and `require` load each
//! required namespace from the first root holding `lib/path.clj` or
//! `lib/path.cljc`, as the JVM's class path does: `app.text-util` is
//! `app/text_util.clj`. A namespace loads once, and is marked loaded before
//! its forms run, so a cyclic require does not recurse. A namespace without a
//! file is not loaded and is not an error: it may name a library the
//! interpreter provides, such as `clojure.string`. Without roots, as in the
//! build's macro interpreters, whose namespaces the CLI loads, nothing loads.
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

use crate::{EvalError, Interp};
use clojure_expand::namespace_decl::Libspec;
use clojure_reader::Resolver;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The source roots and the namespaces loaded from them.
#[derive(Default)]
pub(crate) struct SourceLoader {
    /// Directories searched in order.
    roots: Vec<PathBuf>,
    /// Namespaces already loaded or being loaded.
    loaded: HashSet<String>,
}

/// File extensions of a namespace's source, in search order.
const EXTENSIONS: [&str; 2] = ["clj", "cljc"];

impl Interp {
    /// Makes `ns` and `require` load required namespaces from `roots`,
    /// first root first.
    pub fn declare_source_roots(&mut self, roots: Vec<PathBuf>) {
        self.loader.roots = roots;
    }

    /// Reads `text`, the source file `name`, with its static `ns` aliases
    /// and evaluates its forms in order, returning the last value.
    ///
    /// # Errors
    ///
    /// Returns the first read error, prefixed by `name`, or the first
    /// evaluation failure.
    pub fn eval_file(&mut self, name: &str, text: &str) -> Result<Value, EvalError> {
        let resolver = Resolver::new(self.current_ns.clone()).with_clojure_core();
        let forms = clojure_reader::read_source(0, text, &resolver)
            .map_err(|diagnostics| crate::read_error(name, diagnostics))?;
        let forms = clojure_expand::prefix_lists::flatten(forms)
            .map_err(|diagnostic| crate::read_error(name, diagnostic.into()))?;
        let mut last = Value::Nil;
        for form in &forms {
            last = self.eval_top(&qualify_aliases(form, &self.aliases))?;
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
            if self.loader.loaded.contains(&spec.lib) {
                continue;
            }
            let Some(path) = lib_file(&self.loader.roots, &spec.lib) else {
                continue;
            };
            self.loader.loaded.insert(spec.lib.clone());
            self.load_file(&path)?;
        }
        Ok(())
    }

    /// Evaluates the file at `path`, then restores the current namespace,
    /// its aliases and its referrals.
    fn load_file(&mut self, path: &Path) -> Result<(), EvalError> {
        let name = path.display().to_string();
        let text = std::fs::read_to_string(path)
            .map_err(|error| EvalError::new(format!("{name}: não foi possível ler: {error}")))?;
        let namespace = self.current_ns.clone();
        let aliases = std::mem::take(&mut self.aliases);
        let referrals = std::mem::take(&mut self.referrals);
        let result = self.as_top_level(|it| it.eval_file(&name, &text));
        self.set_namespace(&namespace);
        self.aliases = aliases;
        self.referrals = referrals;
        result.map(drop)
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

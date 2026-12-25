//! Build-time `slurp` and `clojure.java.io/resource` (#1228).
//!
//! A macro helper may read a project file while it expands, as cljfmt's
//! `(comp read-string slurp io/resource)` does. `io/resource` searches the
//! resource roots the embedder declared with
//! [`Interp::declare_resource_roots`], in order, then the source roots, as a
//! JVM classpath holds both (#1228), and returns the first match
//! as a `file:` URL string, since the interpreter has no `java.net.URL`
//! values; a missing name, an absolute name or one that leaves its root with
//! `..` returns nil, as the JVM's class loader does. `slurp` reads a path or a
//! `file:` URL string as UTF-8 text, relative paths from the working
//! directory; options such as `:encoding` are ignored.

use crate::Interp;
use clojure_value::{NativeFn, Value};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

/// Prefix of the URL strings `io/resource` returns.
const FILE_URL: &str = "file:";

/// Installs `slurp`, and `io/resource` over no roots.
pub(crate) fn install(it: &mut Interp) {
    for name in ["slurp", "clojure.core/slurp"] {
        it.define(name, Value::Native(NativeFn::new(name, slurp)));
    }
    it.declare_resource_roots(Vec::new());
}

impl Interp {
    /// Makes `clojure.java.io/resource` search `roots`, the build's resource
    /// directories, first root first, then the source roots
    /// ([`Interp::declare_source_roots`]), as a JVM classpath holds both
    /// (#1228). It is also defined as `resource`, so a `:refer [resource]`
    /// and any qualifier of it reach the same lookup.
    pub fn declare_resource_roots(&mut self, roots: Vec<PathBuf>) {
        self.loader.resources = roots;
        self.install_resource_lookup();
    }

    /// Defines `io/resource` over the resource roots, then the source roots.
    pub(crate) fn install_resource_lookup(&mut self) {
        let roots: Vec<PathBuf> = self
            .loader
            .resources
            .iter()
            .chain(&self.loader.roots)
            .cloned()
            .collect();
        let roots = Rc::new(roots);
        for name in ["clojure.java.io/resource", "resource"] {
            let roots = Rc::clone(&roots);
            let lookup = move |args: &[Value]| resource(&roots, args);
            self.define(name, Value::Native(NativeFn::new(name, lookup)));
        }
    }
}

/// `(io/resource name)`: the `file:` URL of `name` in the first root that
/// holds it as a regular file, or nil.
///
/// # Errors
///
/// Fails for a missing or non-string name.
fn resource(roots: &[PathBuf], args: &[Value]) -> Result<Value, String> {
    let [Value::Str(name), ..] = args else {
        return Err("clojure.java.io/resource requer o nome do recurso".to_string());
    };
    let found = relative_name(name)
        .and_then(|name| {
            roots
                .iter()
                .map(|root| root.join(name))
                .find(|path| path.is_file())
        })
        .and_then(|path| path.canonicalize().ok());
    Ok(found.map_or(Value::Nil, |path| {
        Value::Str(format!("{FILE_URL}{}", path.display()).into())
    }))
}

/// `name` as a path inside a root: relative and without `..`, or `None`.
fn relative_name(name: &str) -> Option<&Path> {
    let path = Path::new(name);
    let inside = path
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    (inside && !name.is_empty()).then_some(path)
}

/// `(slurp source & opts)`: the UTF-8 text of a path or `file:` URL string.
///
/// # Errors
///
/// Fails for a source that is not a string, and for a file that cannot be
/// read as UTF-8 text, naming the path and the system's reason.
fn slurp(args: &[Value]) -> Result<Value, String> {
    let Some(Value::Str(source)) = args.first() else {
        return Err("slurp requer um caminho ou uma URL file: em build-time".to_string());
    };
    let path = source.strip_prefix(FILE_URL).unwrap_or(source);
    std::fs::read_to_string(path)
        .map(|text| Value::Str(text.into()))
        .map_err(|error| format!("slurp: não foi possível ler {path}: {error}"))
}

#[cfg(test)]
#[path = "../tests/unit/resources/mod.rs"]
mod tests;

//! Build-time data readers for custom tagged literals (#753).
//!
//! As Clojure 1.12.5 loads `data_readers.clj` and `data_readers.cljc` from the
//! classpath roots, the build reads them from the root of every source path, in
//! order, and nowhere else: no JAR or classpath scan. Each file holds one map
//! from tag symbol to the qualified symbol of a function Var; a tag mapped to
//! two different Vars is E0136, as is a malformed file.
//!
//! A source file is read before its dependencies are loaded, because its `ns`
//! form names them, but a data reader must run while the file is read, before
//! `quote`, syntax quote and the enclosing collections see the result. Each
//! file is therefore read once with a [`Probe`], which keeps the value of a
//! registered tag in place and records that the file needs it, and the build
//! re-reads the recorded files with a [`Runner`] once every file is loaded
//! ([`resolve_tags`]). The Runner calls the Var's function in a bootstrap
//! interpreter of its namespace, built from that namespace's `ns`, `def`,
//! `defn` and `defn-` forms; like the JVM, it requires that namespace to be
//! loaded before the file that uses the tag, through a `require` of that file
//! or of a file loaded earlier. Otherwise, and when the function fails or
//! returns something that is not a form, the literal is E0047. A file without
//! registered tags is read once, unchanged.
//!
//! Unlike the JVM, the data reader's namespace is not macroexpanded before it
//! is interpreted, and `*default-data-reader-fn*` and `*data-readers*` are not
//! consulted.

mod registry;
mod runner;

use crate::session::BuildSession;
use clojure_diagnostics::{Diagnostic, Diagnostics};
use clojure_reader::{DataReaders, Resolver};
use clojure_span::{SourceId, SourceMap, Span};
use clojure_syntax::{Name, SForm};

pub(crate) use registry::Registry;
use runner::Runner;

/// Data readers that keep a registered tag's value in place and record that
/// the file needs a second read; other tags stay unknown (E0034).
struct Probe<'r> {
    registry: &'r Registry,
    used: bool,
}

impl DataReaders for Probe<'_> {
    fn read_tag(
        &mut self,
        tag: &Name,
        value: SForm,
        _span: Span,
    ) -> Option<Result<SForm, Diagnostic>> {
        self.registry.var_of(tag)?;
        self.used = true;
        Some(Ok(value))
    }
}

/// Reads source `src` of `text` in namespace `user` with the core identity
/// profile, as every project file is read, and reports whether it uses a tag
/// of `registry`, so that [`resolve_tags`] must read it again. Prefix lists of
/// its `ns` form are flattened ([`clojure_expand::prefix_lists`]).
///
/// # Errors
///
/// The reader's diagnostics, including E0034 for a tag outside `registry`, and
/// E0137 for a malformed prefix list.
pub(crate) fn read_project_source(
    src: SourceId,
    text: &str,
    registry: &Registry,
) -> Result<(Vec<SForm>, bool), Diagnostics> {
    let initial = Resolver::new("user").with_clojure_core();
    if registry.is_empty() {
        let forms = clojure_reader::read_source(src, text, &initial)?;
        return Ok((clojure_expand::prefix_lists::flatten(forms)?, false));
    }
    let mut probe = Probe {
        registry,
        used: false,
    };
    let forms = clojure_reader::read_source_with(src, text, &initial, &mut probe)?;
    Ok((clojure_expand::prefix_lists::flatten(forms)?, probe.used))
}

/// Re-reads the files of `forms` listed in `tagged` with the data readers of
/// `registry`, in load order, and returns the program with their forms
/// replaced. Each file sees the namespaces of the forms before it.
///
/// `forms` holds every file's forms contiguously, dependencies first, so it
/// must not yet contain forms appended after the entry file.
///
/// # Errors
///
/// The reader's diagnostics for a re-read file, and E0047 for a data reader
/// whose namespace is not loaded or whose call fails.
pub(crate) fn resolve_tags(
    forms: Vec<SForm>,
    tagged: &[SourceId],
    registry: &Registry,
    sm: &SourceMap,
    session: &BuildSession,
) -> Result<Vec<SForm>, Diagnostics> {
    if tagged.is_empty() {
        return Ok(forms);
    }
    let mut runner = Runner::new(registry, session);
    let mut output = Vec::with_capacity(forms.len());
    for (source, file) in split_by_source(forms) {
        if !tagged.contains(&source) {
            output.extend(file);
            continue;
        }
        runner.set_loaded(&output);
        let initial = Resolver::new("user").with_clojure_core();
        let file =
            clojure_reader::read_source_with(source, sm.text(source), &initial, &mut runner)?;
        output.extend(clojure_expand::prefix_lists::flatten(file)?);
    }
    Ok(output)
}

/// Splits `forms` into runs of consecutive forms of one source.
fn split_by_source(forms: Vec<SForm>) -> Vec<(SourceId, Vec<SForm>)> {
    let mut runs: Vec<(SourceId, Vec<SForm>)> = Vec::new();
    for form in forms {
        match runs.last_mut() {
            Some((source, run)) if *source == form.span.source => run.push(form),
            _ => runs.push((form.span.source, vec![form])),
        }
    }
    runs
}

#[cfg(test)]
#[path = "../tests/unit/data_readers/mod.rs"]
mod tests;

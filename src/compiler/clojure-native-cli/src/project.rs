//! Offline, deterministic namespace-dependency loading for `build`.
//!
//! Resolves a source file's `:require` clauses and any qualified reference to a
//! compiler-owned built-in namespace (ADR-0013 §8) into a topologically ordered
//! form list, with no Maven, JAR, Git, or network access.

use clojure_span::SourceMap;

/// Compiler-owned built-in namespaces, embedded and resolved ahead of any local
/// `--source-path` root (ADR-0013 §8). Offline and deterministic.
pub(crate) const BUILTIN_MODULES: &[(&str, &str)] = &[
    ("cljn.io", include_str!("../../../stdlib/cljn/io.clj")),
    (
        "cljn.process",
        include_str!("../../../stdlib/cljn/process.clj"),
    ),
    (
        "clojure.core.async.impl.protocols",
        include_str!("../../../stdlib/clojure/core/async/impl/protocols.clj"),
    ),
    (
        "clojure.core.async",
        include_str!("../../../stdlib/clojure/core/async.clj"),
    ),
    (
        "clojure.core.protocols",
        include_str!("../../../stdlib/clojure/core/protocols.clj"),
    ),
    (
        "clojure.edn",
        include_str!("../../../stdlib/clojure/edn.clj"),
    ),
    (
        "clojure.string",
        include_str!("../../../stdlib/clojure/string.clj"),
    ),
    (
        "clojure.set",
        include_str!("../../../stdlib/clojure/set.clj"),
    ),
    (
        "clojure.pprint",
        include_str!("../../../stdlib/clojure/pprint.clj"),
    ),
    (
        "clojure.instant",
        include_str!("../../../stdlib/clojure/instant.clj"),
    ),
    (
        "clojure.template",
        include_str!("../../../stdlib/clojure/template.clj"),
    ),
    (
        "clojure.test",
        include_str!("../../../stdlib/clojure/test.clj"),
    ),
    (
        "clojure.walk",
        include_str!("../../../stdlib/clojure/walk.clj"),
    ),
    (
        "clojure.zip",
        include_str!("../../../stdlib/clojure/zip.clj"),
    ),
    (
        "clojure.data",
        include_str!("../../../stdlib/clojure/data.clj"),
    ),
    (
        "clojure.core.reducers",
        include_str!("../../../stdlib/clojure/core/reducers.clj"),
    ),
    (
        "clojure.core.rrb-vector",
        include_str!("../../../stdlib/clojure/core/rrb_vector.clj"),
    ),
    (
        "clojure.java.browse",
        include_str!("../../../stdlib/clojure/java/browse.clj"),
    ),
    (
        "clojure.stacktrace",
        include_str!("../../../stdlib/clojure/stacktrace.clj"),
    ),
    (
        "clojure.main",
        include_str!("../../../stdlib/clojure/main.clj"),
    ),
    (
        "clojure.repl",
        include_str!("../../../stdlib/clojure/repl.clj"),
    ),
    (
        "clojure.java.io",
        include_str!("../../../stdlib/clojure/java/io.clj"),
    ),
    (
        "clojure.java.shell",
        include_str!("../../../stdlib/clojure/java/shell.clj"),
    ),
    (
        "cljn.http.request",
        include_str!("../../../stdlib/cljn/http/request.clj"),
    ),
    (
        "cljn.http.response",
        include_str!("../../../stdlib/cljn/http/response.clj"),
    ),
    (
        "cljn.pedestal.chain",
        include_str!("../../../stdlib/cljn/pedestal/chain.clj"),
    ),
    (
        "cljn.pedestal.route",
        include_str!("../../../stdlib/cljn/pedestal/route.clj"),
    ),
    (
        "cljn.pedestal.connector",
        include_str!("../../../stdlib/cljn/pedestal/connector.clj"),
    ),
    (
        "cljn.pedestal.service",
        include_str!("../../../stdlib/cljn/pedestal/service.clj"),
    ),
];

/// The forms appended after the entry namespace for the loaded built-in
/// namespaces that must run work at program exit, with `span` as their span.
///
/// `clojure.core.async` runs its dispatch queue to empty (ADR-0023), so callbacks
/// and `go` blocks accepted before the last top-level form still run.
pub(crate) fn exit_forms(
    loaded: &std::collections::HashSet<String>,
    span: clojure_span::Span,
) -> Vec<clojure_syntax::SForm> {
    use clojure_syntax::{Form, Name, SForm};
    if !loaded.contains("clojure.core.async") {
        return Vec::new();
    }
    let drain = Form::Symbol(Name::qualified("clojure.core.async", "__run-pending!"));
    vec![SForm::new(Form::List(vec![SForm::new(drain, span)]), span)]
}

/// Namespaces that every program already contains: the compiled core is
/// linked into each build, so an explicit `(:require [clojure.core :as c])`
/// or `(:use [clojure.core ...])` loads no source and only declares names
/// (#924). The analyzer resolves the alias and referred names to the core.
const PRELOADED_NAMESPACES: &[&str] = &["clojure.core"];

/// Whether `ns` is part of every program and must not be loaded from a file.
pub(crate) fn is_preloaded(ns: &str) -> bool {
    PRELOADED_NAMESPACES.contains(&ns)
}

/// Returns the embedded source of a built-in namespace, if any.
pub(crate) fn builtin_source(ns: &str) -> Option<&'static str> {
    BUILTIN_MODULES
        .iter()
        .find(|(name, _)| *name == ns)
        .map(|(_, src)| *src)
}

/// Extracts required namespace names from the `ns` form's `:require` and `:use`
/// clauses (`:use` loads its targets too, issue #244) and from the literal
/// libspecs of top-level `require` calls (#1311), as
/// [`clojure_reader::top_level_requires`] finds them.
///
/// Only literal `(ns name (:require spec...))` and quoted `require` arguments
/// are inspected, with the libspec grammar of
/// [`clojure_expand::namespace_decl`] (ADR-0013). A spec with an
/// `:as-alias` declares only reader qualification and does not load a
/// dependency.
pub(crate) fn parse_requires(forms: &[clojure_syntax::SForm]) -> Vec<String> {
    let mut requires = declared_requires(forms);
    requires.extend(forms.iter().flat_map(called_requires));
    requires
}

/// Whether `spec` loads its namespace: an `:as-alias` only declares reader
/// qualification.
fn loads(spec: &clojure_expand::namespace_decl::Libspec) -> bool {
    use clojure_expand::namespace_decl::AliasKind;
    !spec
        .aliases
        .iter()
        .any(|alias| alias.kind == AliasKind::AsAlias)
}

/// The namespaces the `ns` forms among `forms` load, by their `:require` and
/// `:use` clauses, in declaration order.
fn declared_requires(forms: &[clojure_syntax::SForm]) -> Vec<String> {
    use clojure_expand::namespace_decl::libspecs;
    use clojure_syntax::Form;
    forms
        .iter()
        .filter(|form| starts_with_ns(form))
        .filter_map(|form| match form.node.strip_meta() {
            Form::List(items) => Some(libspecs(items.get(2..).unwrap_or_default())),
            _ => None,
        })
        .flatten()
        .filter(loads)
        .map(|spec| spec.lib)
        .collect()
}

/// The namespaces top-level `form` loads through the literal libspecs of its
/// `require` calls (#1311); empty for any other form.
fn called_requires(form: &clojure_syntax::SForm) -> Vec<String> {
    use clojure_expand::namespace_decl::{libspec, Clause};
    clojure_reader::top_level_requires(form)
        .iter()
        .filter_map(|spec| libspec(spec, Clause::Require))
        .filter(loads)
        .map(|spec| spec.lib)
        .collect()
}

/// Collects compiler-owned built-in namespaces referenced through a qualified
/// symbol (for example `cljn.io/exists?`) without an explicit `:require`.
///
/// The `cljn.io` and `cljn.process` namespaces are always-available native I/O
/// sugar (issue #103): using a qualified name is enough to pull in the built-in
/// module. Only namespaces backed by [`builtin_source`] are auto-loaded, so a
/// typo in a user namespace still fails as an unresolved reference.
pub(crate) fn implicit_builtin_requires(forms: &[clojure_syntax::SForm]) -> Vec<String> {
    use clojure_syntax::Form;
    fn walk(form: &Form, out: &mut Vec<String>) {
        match form {
            Form::Symbol(s) => {
                if let Some(ns) = &s.ns {
                    if builtin_source(ns).is_some() && !out.iter().any(|n| n == ns) {
                        out.push(ns.clone());
                    }
                }
            }
            Form::List(items) | Form::Vector(items) | Form::Set(items) => {
                for i in items {
                    walk(i.node.strip_meta(), out);
                }
            }
            Form::Map(pairs) => {
                for (k, v) in pairs {
                    walk(k.node.strip_meta(), out);
                    walk(v.node.strip_meta(), out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for f in forms {
        walk(f.node.strip_meta(), &mut out);
    }
    out
}

/// Resolves a namespace name to a source file within the given roots.
///
/// Dots become directory separators and hyphens become underscores in each path
/// segment. Roots are searched in order, with `.clj` ahead of `.cljc` in each root.
fn resolve_ns_path(ns: &str, roots: &[std::path::PathBuf]) -> Option<std::path::PathBuf> {
    let rel = ns.replace('.', "/").replace('-', "_");
    roots
        .iter()
        .flat_map(|root| {
            let path = root.join(&rel);
            ["clj", "cljc"]
                .into_iter()
                .map(move |extension| path.with_extension(extension))
        })
        .find(|path| path.is_file())
}

/// Where `build` finds sources: the source-path roots, in resolution order,
/// and the data readers of their `data_readers` files (#753).
pub(crate) struct Project {
    /// Source-path roots; the entry file's directory is the last one.
    pub(crate) roots: Vec<std::path::PathBuf>,
    /// Tag-to-Var map of the roots' `data_readers` files.
    pub(crate) readers: crate::data_readers::Registry,
}

/// Progress of dependency loading: namespaces already loaded, the chain being
/// loaded (for cycle detection), and the files that use a data reader tag and
/// must be read again once loading ends.
#[derive(Default)]
pub(crate) struct LoadState {
    /// Namespaces whose forms are already in the program.
    pub(crate) loaded: std::collections::HashSet<String>,
    /// Namespaces being loaded whose `ns` form is already in the program, so
    /// that a require of one loads nothing, as the JVM's `ns` adds the
    /// namespace to `*loaded-libs*` before the forms that follow it (#1346).
    declared: std::collections::HashSet<String>,
    /// Namespaces being loaded, outermost first.
    stack: Vec<String>,
    /// Sources read with a data reader tag, in load order.
    pub(crate) tagged: Vec<clojure_span::SourceId>,
}

/// Loads `requires` and their transitive dependencies into `out`, in dependency
/// (post-order) order, before any dependent, skipping the namespaces that
/// [`is_preloaded`] names and those already loaded or declared. Detects cycles
/// and missing files, and records in `state` each file that uses a tag of
/// `project.readers`.
///
/// Resolution is offline and deterministic: no Maven, JAR, Git, or network access.
pub(crate) fn load_deps(
    requires: &[String],
    project: &Project,
    sm: &mut SourceMap,
    state: &mut LoadState,
    out: &mut Vec<clojure_syntax::SForm>,
) -> Result<(), String> {
    for ns in requires {
        if is_preloaded(ns) || state.loaded.contains(ns) || state.declared.contains(ns) {
            continue;
        }
        if state.stack.contains(ns) {
            return Err(format!(
                "ciclo de dependência de namespace: {} -> {ns}",
                state.stack.join(" -> ")
            ));
        }
        load_namespace(ns, project, sm, state, out)?;
    }
    Ok(())
}

/// Loads the source of namespace `ns` into `out`: first what its `ns` form
/// requires and the built-in modules it names, then its forms in order. A
/// top-level `require` loads its namespaces where it stands, as the JVM
/// evaluates it, and a copy of the `ns` form follows them, so the forms after
/// it belong to `ns` again (#1346).
fn load_namespace(
    ns: &str,
    project: &Project,
    sm: &mut SourceMap,
    state: &mut LoadState,
    out: &mut Vec<clojure_syntax::SForm>,
) -> Result<(), String> {
    let (source_name, text) = namespace_source(ns, &project.roots)?;
    let sid = sm.add(source_name, text.clone());
    let (forms, tagged) = crate::data_readers::read_project_source(sid, &text, &project.readers)
        .map_err(|d| d.render(sm))?;
    let mut declared = declared_requires(&forms);
    declared.extend(implicit_builtin_requires(&forms));
    // A built-in module may reference its own qualified names (for example a
    // `cljn.io` helper naming `cljn.io/IOException`); dropping the self-edge
    // keeps the auto-load scan from reporting a spurious dependency cycle.
    declared.retain(|dep| dep != ns);
    state.stack.push(ns.to_owned());
    load_deps(&declared, project, sm, state, out)?;
    state.declared.insert(ns.to_owned());
    let ns_form = forms.iter().find(|form| starts_with_ns(form)).cloned();
    for form in forms {
        let before = out.len();
        load_deps(&called_requires(&form), project, sm, state, out)?;
        if out.len() > before {
            out.extend(ns_form.clone());
        }
        out.push(form);
    }
    state.stack.pop();
    state.declared.remove(ns);
    if tagged {
        state.tagged.push(sid);
    }
    state.loaded.insert(ns.to_owned());
    Ok(())
}

/// What [`load_entry`] tells the build about the loaded program.
pub(crate) struct LoadedEntry {
    /// Every namespace loaded for the entry.
    pub(crate) loaded: std::collections::HashSet<String>,
    /// Span of the entry's last form, where the exit forms are attributed.
    pub(crate) exit_span: Option<clojure_span::Span>,
}

/// Reads entry source `entry` (already in `sm`), loads its dependencies from
/// `roots` into `forms` before it, appends the entry's forms, and re-reads the
/// files that use a data reader tag (#753), with interpreters drawing names
/// from `gensym`. Then declares `roots` and the loaded namespaces to
/// `session`, so a macro body's `require` of another namespace loads it
/// (#1246).
///
/// # Errors
///
/// The rendered E0136 of a malformed `data_readers` file, any reader or
/// data reader diagnostic, and the messages of [`load_deps`].
pub(crate) fn load_entry(
    entry: clojure_span::SourceId,
    roots: Vec<std::path::PathBuf>,
    sm: &mut SourceMap,
    forms: &mut Vec<clojure_syntax::SForm>,
    session: &crate::session::BuildSession,
) -> Result<LoadedEntry, String> {
    let readers = crate::data_readers::Registry::load(&roots, sm).map_err(|d| d.render(sm))?;
    let project = Project { roots, readers };
    let text = sm.text(entry).to_string();
    let (entry_forms, tagged) =
        crate::data_readers::read_project_source(entry, &text, &project.readers)
            .map_err(|d| d.render(sm))?;
    let mut requires = parse_requires(&entry_forms);
    requires.extend(implicit_builtin_requires(&entry_forms));
    let mut state = LoadState::default();
    load_deps(&requires, &project, sm, &mut state, forms)?;
    if tagged {
        state.tagged.push(entry);
    }
    let exit_span = entry_forms.last().map(|form| form.span);
    forms.extend(user_namespace_form(&entry_forms));
    forms.extend(entry_forms);
    let program = std::mem::take(forms);
    *forms =
        crate::data_readers::resolve_tags(program, &state.tagged, &project.readers, sm, session)
            .map_err(|d| d.render(sm))?;
    session.declare_project(project.roots.clone(), state.loaded.clone());
    Ok(LoadedEntry {
        loaded: state.loaded,
        exit_span,
    })
}

/// The `(ns user)` form that a namespace-less entry starts with, or `None`
/// when its first form is an `ns` form or it has none.
///
/// INVARIANT: the analyzer and the macro expander mangle each definition by
/// the last `ns` form before it. Without this form, an entry that does not
/// start with `ns` would define its vars in the namespace of the file loaded
/// before it, the compiled core or a dependency, and replace their functions
/// of the same name. On the JVM those vars belong to `user` (ADR-0028 G2,
/// #982).
pub(crate) fn user_namespace_form(
    entry: &[clojure_syntax::SForm],
) -> Option<clojure_syntax::SForm> {
    use clojure_syntax::{Form, Name};
    let first = entry.first()?;
    if starts_with_ns(first) {
        return None;
    }
    let span = clojure_span::Span::point(first.span.source, first.span.start);
    let symbol = |name: &str| clojure_span::Spanned::new(Form::Symbol(Name::simple(name)), span);
    Some(clojure_span::Spanned::new(
        Form::List(vec![symbol("ns"), symbol("user")]),
        span,
    ))
}

/// Whether `form` is a list headed by the unqualified symbol `ns`.
fn starts_with_ns(form: &clojure_syntax::SForm) -> bool {
    use clojure_syntax::Form;
    let Form::List(items) = form.node.strip_meta() else {
        return false;
    };
    matches!(
        items.first().map(|head| head.node.strip_meta()),
        Some(Form::Symbol(head)) if head.ns.is_none() && head.name == "ns"
    )
}

/// The source name and text of namespace `ns`: a built-in compiler-owned
/// source, which resolves before the local source path, or the file under
/// `roots`.
fn namespace_source(ns: &str, roots: &[std::path::PathBuf]) -> Result<(String, String), String> {
    if let Some(src) = builtin_source(ns) {
        return Ok((
            ns.replace('.', "/").replace('-', "_") + ".clj",
            src.to_string(),
        ));
    }
    let Some(path) = resolve_ns_path(ns, roots) else {
        return Err(format!("namespace não encontrado no source-path: {ns}"));
    };
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("erro ao ler {}: {e}", path.display()))?;
    Ok((path.display().to_string(), text))
}

#[cfg(test)]
#[path = "../tests/unit/project/mod.rs"]
mod tests;

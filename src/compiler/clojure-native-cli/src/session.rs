//! The state one `clojure-native build` shares among its build-time
//! interpreters (#1193).
//!
//! Each namespace's macros, the helper namespaces they call and the data
//! readers run in their own [`Interp`]. They share the build's generated-name
//! counter, so names from different interpreters never repeat (#247, #753),
//! and the public names of the compiled core, so a build-time `resolve` finds
//! a `clojure.core` function the bootstrap does not define (#874), and the
//! `--resource-path` roots that a build-time `io/resource` searches (#1228).
//! Each also evaluates the compiled core's tranche (#1197, see
//! `clojure_interp`'s `core_tranche` module), which the session selects once,
//! and loads any other compiled-core definition on first use from the index
//! the session builds once (#1235), and the embedded `src/stdlib/`
//! namespaces its code requires (#1236).
//! [`BuildSession::interpreter`] is the one place that creates them.
//!
//! `clojure-native run` takes its interpreter from a session too, through
//! [`script_interpreter`], which also loads the namespaces the script
//! requires from its source roots.

use crate::macroexpand::caller_classes::{CallerClass, CallerContext, SharedCaller};
use clojure_interp::{CompiledDefinitions, GensymCounter, Interp};
use clojure_syntax::{Form, SForm};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

/// Heads of the top-level core forms whose second item names a public Var.
const DEFINING_HEADS: [&str; 5] = ["def", "defn", "defmacro", "defmulti", "defonce"];

/// What the build-time interpreters of one build share.
#[derive(Default)]
pub(crate) struct BuildSession {
    gensym: GensymCounter,
    compiled_core: Rc<HashSet<String>>,
    resource_roots: Vec<PathBuf>,
    /// The compiled-core definitions each interpreter evaluates (#1197).
    tranche: Rc<Vec<SForm>>,
    /// The compiled-core definitions an interpreter loads on first use (#1235).
    definitions: Rc<CompiledDefinitions>,
    /// The embedded `clojure.*` namespaces a `require` loads, by name
    /// (#1236). The `cljn.*` native I/O namespaces stay out: their bodies
    /// call runtime I/O the interpreter does not provide (ADR-0030 AD1).
    builtins: Rc<HashMap<&'static str, &'static str>>,
    /// The source roots and the namespaces the build loaded from them, once
    /// the build declares them ([`BuildSession::declare_project`]).
    project: RefCell<Option<Project>>,
    /// The namespace whose macro call is expanding and its classes, which
    /// every interpreter of the build declares before a macro or a forwarded
    /// function runs (#1259).
    caller: SharedCaller,
}

/// The source roots of a build and the namespaces it loaded from them.
#[derive(Clone)]
struct Project {
    roots: Vec<PathBuf>,
    loaded: Rc<HashSet<String>>,
}

impl BuildSession {
    /// A session whose compiled core is `core`, the forms of `core_compiled.clj`,
    /// and whose resources are the files of `resource_roots`, first root first.
    ///
    /// The tranche is selected with a probe interpreter, so a core that fails
    /// to load leaves it empty and the session's first interpreter reports
    /// the failure.
    pub(crate) fn new(core: &[SForm], resource_roots: Vec<PathBuf>) -> Self {
        let tranche = Interp::with_core()
            .map(|probe| probe.compiled_tranche(core))
            .unwrap_or_default();
        Self {
            gensym: GensymCounter::default(),
            compiled_core: Rc::new(public_definitions(core)),
            resource_roots,
            tranche: Rc::new(tranche),
            definitions: Rc::new(CompiledDefinitions::new(core)),
            builtins: Rc::new(interpreted_builtins()),
            project: RefCell::new(None),
            caller: SharedCaller::default(),
        }
    }

    /// The build's shared caller context, for one namespace's interpreter.
    pub(crate) fn caller(&self) -> SharedCaller {
        Rc::clone(&self.caller)
    }

    /// Records `namespace` and its `classes` as the caller of the macro call
    /// about to expand.
    pub(crate) fn set_caller(&self, namespace: &str, classes: Vec<CallerClass>) {
        *self.caller.borrow_mut() = CallerContext {
            namespace: namespace.to_owned(),
            classes,
        };
    }

    /// Makes the interpreters created from now on load a namespace that a
    /// macro body requires from `roots`, unless it is one of `loaded`, the
    /// namespaces the build itself loads (#1246). An embedded namespace
    /// stays loadable: the interpreter loads its source on first use, while
    /// the build compiles it separately.
    pub(crate) fn declare_project(&self, roots: Vec<PathBuf>, mut loaded: HashSet<String>) {
        loaded.retain(|namespace| !self.builtins.contains_key(namespace.as_str()));
        let loaded = Rc::new(loaded);
        *self.project.borrow_mut() = Some(Project { roots, loaded });
    }

    /// Creates a build-time interpreter with the bootstrap core and the
    /// compiled core's tranche, the build's gensym counter, the compiled
    /// core's names and on-demand definitions, the embedded namespaces, the
    /// resource roots, the declared project's source roots and the command's
    /// stack budget.
    ///
    /// # Errors
    ///
    /// Returns the evaluation failure message of the bootstrap core or the
    /// tranche.
    pub(crate) fn interpreter(&self) -> Result<Interp, String> {
        let mut interp = Interp::with_core_and_gensym(self.gensym.clone())?;
        interp.load_core_forms(&self.tranche).map_err(|e| e.msg)?;
        interp.declare_compiled_core(Rc::clone(&self.compiled_core));
        interp.declare_compiled_definitions(Rc::clone(&self.definitions));
        interp.declare_builtin_namespaces(Rc::clone(&self.builtins));
        interp.declare_resource_roots(self.resource_roots.clone());
        if let Some(project) = self.project.borrow().clone() {
            interp.declare_source_roots(project.roots);
            interp.mark_namespaces_loaded(project.loaded.iter().cloned());
        }
        Ok(crate::command_thread::budgeted(interp))
    }
}

/// The embedded namespaces the build-time interpreter loads from source: the
/// `clojure.*` ones, which need no native runtime I/O.
fn interpreted_builtins() -> HashMap<&'static str, &'static str> {
    crate::project::BUILTIN_MODULES
        .iter()
        .copied()
        .filter(|(name, _)| name.starts_with("clojure."))
        .collect()
}

/// The session of a command that only interprets, `run` or `eval`: the
/// compiled core read from `core_compiled.clj`, without resources.
///
/// # Errors
///
/// Returns the rendered message of a compiled-core reader error.
pub(crate) fn script_session() -> Result<BuildSession, String> {
    let core = crate::core_forms(&mut clojure_span::SourceMap::new(), &[])?;
    Ok(BuildSession::new(&core, Vec::new()))
}

/// The interpreter of `clojure-native run`: a [`script_session`]'s
/// interpreter that loads required namespaces from `source_roots`, first
/// root first, and reads the tags of their `data_readers` files (#1246).
///
/// # Errors
///
/// Returns the compiled core's reader failure, the bootstrap core's
/// evaluation failure message, or the rendered E0136 of a malformed
/// `data_readers` file.
pub(crate) fn script_interpreter(source_roots: Vec<PathBuf>) -> Result<Interp, String> {
    let mut sm = clojure_span::SourceMap::new();
    let readers = crate::data_readers::Registry::load(&source_roots, &mut sm)
        .map_err(|diagnostic| diagnostic.render(&sm))?;
    let mut interp = script_session()?.interpreter()?;
    interp.declare_source_roots(source_roots);
    interp.declare_data_readers(readers.vars());
    Ok(interp)
}

/// The source roots of `run <entry> args...`: each `--source-path dir` of
/// `args`, then the entry's directory, as `build` resolves them (ADR-0013).
pub(crate) fn script_source_roots(entry: &str, args: &[String]) -> Vec<PathBuf> {
    let flagged = args
        .windows(2)
        .filter(|pair| pair[0] == "--source-path")
        .map(|pair| PathBuf::from(&pair[1]));
    let parent = std::path::Path::new(entry).parent().map(PathBuf::from);
    flagged.chain(parent).collect()
}

/// The names that the top-level `def`, `defn`, `defmacro`, `defmulti` and
/// `defonce` forms of `forms` define, without `defn-`, `^:private` names and
/// the `__`-prefixed names that implement the compiled core.
fn public_definitions(forms: &[SForm]) -> HashSet<String> {
    forms.iter().filter_map(public_definition).collect()
}

/// The public name `form` defines, if it is a defining form.
fn public_definition(form: &SForm) -> Option<String> {
    let Form::List(items) = &form.node else {
        return None;
    };
    let [head, target, ..] = items.as_slice() else {
        return None;
    };
    let Form::Symbol(head) = &head.node else {
        return None;
    };
    let defining = head.ns.is_none() && DEFINING_HEADS.contains(&head.name.as_str());
    let (name, private) = defined_name(target)?;
    (defining && !private && !name.starts_with("__")).then_some(name)
}

/// The symbol `target` names and whether its metadata marks it private.
fn defined_name(target: &SForm) -> Option<(String, bool)> {
    match &target.node {
        Form::Symbol(name) if name.ns.is_none() => Some((name.name.clone(), false)),
        Form::Meta { meta, form } => {
            let (name, private) = defined_name(form.as_ref())?;
            Some((name, private || marks_private(meta.as_ref())))
        }
        _ => None,
    }
}

/// Whether reader metadata `meta` is `:private` or a map with `:private true`.
fn marks_private(meta: &SForm) -> bool {
    let is_private = |form: &Form| matches!(form, Form::Keyword(key) if key.ns.is_none() && key.name == "private");
    match &meta.node {
        Form::Map(entries) => entries
            .iter()
            .any(|(key, value)| is_private(&key.node) && matches!(value.node, Form::Bool(true))),
        other => is_private(other),
    }
}

#[cfg(test)]
#[path = "../tests/unit/session/mod.rs"]
mod tests;

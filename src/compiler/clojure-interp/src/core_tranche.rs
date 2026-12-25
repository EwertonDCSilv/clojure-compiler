//! The tranche of the compiled core that the build-time interpreter
//! evaluates (#1197).
//!
//! The functions of [`TRANCHE`] have one source, `core_compiled.clj`: the
//! CLI's build session reads that file and gives its forms to
//! [`Interp::load_compiled_tranche`], which evaluates the tranche's
//! definitions in `clojure.core` in place of interpreter copies. A root may
//! call helpers of the compiled core; [`tranche_forms`] adds every top-level
//! definition the roots reach that the interpreter does not define itself, so
//! a compiled helper never replaces one of the interpreter's own functions.
//!
//! The tranche holds pure map and sequence functions whose bodies use only
//! forms the interpreter evaluates, the lazy ones on [`crate::lazy`] (#1198).
//! The lazy `partition`, `partition-by` and `tree-seq` replace the interpreter's eager
//! copies, which a session without the compiled core keeps (#1285).
//! `filter`, `iterate` and `repeat` stay the interpreter's, since their
//! compiled definitions use runtime objects, and so does the eager `concat`,
//! which syntax-quote expansions call.

use crate::inventory::Support;
use crate::{EvalError, Interp};
use clojure_syntax::{Form, SForm};
use std::collections::{HashMap, HashSet};

/// The compiled-core functions the interpreter takes from `core_compiled.clj`.
pub(crate) const TRANCHE: [&str; 65] = [
    "get-in",
    "assoc-in",
    "update-in",
    "merge-with",
    "select-keys",
    "find",
    "frequencies",
    "group-by",
    "zipmap",
    "reduce-kv",
    "every-pred",
    "some-fn",
    "fnil",
    "max-key",
    "min-key",
    "simple-symbol?",
    "simple-keyword?",
    "qualified-symbol?",
    "qualified-keyword?",
    "split-with",
    "mapv",
    "rseq",
    "map",
    "remove",
    "take",
    "drop",
    "take-while",
    "drop-while",
    "mapcat",
    "interleave",
    "keep",
    "keep-indexed",
    "distinct",
    "take-nth",
    "interpose",
    "map-indexed",
    "dedupe",
    "reductions",
    "cycle",
    "partition-all",
    "partition",
    "partition-by",
    "tree-seq",
    "butlast",
    "drop-last",
    "nthrest",
    "nthnext",
    "doall",
    "dorun",
    "repeatedly",
    "some",
    "every?",
    "reduce",
    "reduced",
    "reduced?",
    "ensure-reduced",
    "unreduced",
    "into",
    "completing",
    "transduce",
    "sequence",
    "range",
    "cat",
    "eduction",
    "concat",
];

impl Interp {
    /// Evaluates in `clojure.core` the forms of `core`, the compiled core,
    /// that `tranche_forms` selects for this interpreter, and returns to
    /// the current namespace.
    ///
    /// # Errors
    ///
    /// Returns the first evaluation failure; the namespace is restored.
    pub fn load_compiled_tranche(&mut self, core: &[SForm]) -> Result<(), EvalError> {
        let forms = self.compiled_tranche(core);
        self.load_core_forms(&forms)
    }

    /// The forms of `core`, the compiled core, that this interpreter
    /// evaluates as the tranche: see `tranche_forms`.
    pub fn compiled_tranche(&self, core: &[SForm]) -> Vec<SForm> {
        tranche_forms(core, |name| self.support(name) != Support::Absent)
    }

    /// Evaluates `forms` in `clojure.core`, outside any calling function's
    /// namespace, then returns to the current namespace and caller.
    ///
    /// # Errors
    ///
    /// Returns the first evaluation failure; the namespace is restored.
    pub fn load_core_forms(&mut self, forms: &[SForm]) -> Result<(), EvalError> {
        let namespace = self.current_ns.clone();
        // INVARIANT: no calling closure's namespace is active while the forms
        // load, so their functions belong to `clojure.core` even when an
        // on-demand load runs inside a user function (#1235).
        self.set_namespace("clojure.core");
        let result = self.outside_closures(|it| {
            forms
                .iter()
                .try_for_each(|form| it.eval_top(form).map(drop))
        });
        self.set_namespace(&namespace);
        result
    }
}

/// Heads of the top-level forms that define a name; a `defprotocol` is
/// indexed by its protocol name and also defines its methods (#1358).
const DEFINING_HEADS: [&str; 5] = ["def", "defn", "defn-", "defonce", "defprotocol"];

/// The forms of `core` the interpreter evaluates: the definition of each
/// [`TRANCHE`] root and of each name they reach, directly or through other
/// such definitions, that `defined` reports the interpreter lacks, in the
/// order of `core`.
pub(crate) fn tranche_forms(core: &[SForm], defined: impl Fn(&str) -> bool) -> Vec<SForm> {
    let definitions: HashMap<&str, &SForm> = core
        .iter()
        .filter_map(|form| defined_name(form).map(|name| (name, form)))
        .collect();
    let lookup = |name: &str| definitions.get(name).copied();
    let reached = reached_definitions(lookup, TRANCHE, defined);
    core.iter()
        .filter(|form| defined_name(form).is_some_and(|name| reached.contains(name)))
        .cloned()
        .collect()
}

/// The names of the definitions `roots` reach: each root `lookup` finds, and
/// each name its definition mentions, at any depth, that `lookup` finds and
/// `defined` reports the interpreter lacks, then theirs, and so on.
pub(crate) fn reached_definitions<'c>(
    lookup: impl Fn(&str) -> Option<&'c SForm>,
    roots: impl IntoIterator<Item = &'c str>,
    defined: impl Fn(&str) -> bool,
) -> HashSet<&'c str> {
    let mut reached: HashSet<&str> = HashSet::new();
    let mut pending: Vec<&str> = roots.into_iter().collect();
    while let Some(name) = pending.pop() {
        let Some(form) = lookup(name) else {
            continue;
        };
        if !reached.insert(name) {
            continue;
        }
        let mut symbols = Vec::new();
        collect_symbols(&form.node, &mut symbols);
        pending.extend(
            symbols
                .into_iter()
                .filter(|symbol| lookup(symbol).is_some() && !defined(symbol)),
        );
    }
    reached
}

/// The name a top-level `def`, `defn`, `defn-`, `defonce` or `defprotocol`
/// form defines.
pub(crate) fn defined_name(form: &SForm) -> Option<&str> {
    let Form::List(items) = &form.node else {
        return None;
    };
    let [head, target, ..] = items.as_slice() else {
        return None;
    };
    let Form::Symbol(head) = &head.node else {
        return None;
    };
    if head.ns.is_some() || !DEFINING_HEADS.contains(&head.name.as_str()) {
        return None;
    }
    match target.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() => Some(name.name.as_str()),
        _ => None,
    }
}

/// Appends every unqualified symbol of `node`, at any depth, to `out`.
fn collect_symbols<'f>(node: &'f Form, out: &mut Vec<&'f str>) {
    match node {
        Form::Symbol(name) if name.ns.is_none() => out.push(name.name.as_str()),
        Form::List(items) | Form::Vector(items) | Form::Set(items) => {
            items
                .iter()
                .for_each(|item| collect_symbols(&item.node, out));
        }
        Form::Map(pairs) => pairs.iter().for_each(|(key, value)| {
            collect_symbols(&key.node, out);
            collect_symbols(&value.node, out);
        }),
        Form::Meta { form, .. } => collect_symbols(&form.node, out),
        _ => {}
    }
}

#[cfg(test)]
#[path = "../tests/unit/core_tranche/mod.rs"]
mod tests;

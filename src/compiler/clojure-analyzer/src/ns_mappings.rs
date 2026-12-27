//! Namespace mapping tables for `ns-interns`, `ns-publics`, `ns-refers`,
//! `ns-map` and `class?` (#902).
//!
//! Namespaces are fixed at build time, so the reflection pass
//! ([`crate::reflection`]) appends these synthesized `clojure.core` functions
//! when a program uses a reflection form:
//!
//! - `__cljn-ns-mapping-table` returns
//!   `{:namespaces {ns {:interns {sym var} :private #{sym} :refers {sym target}
//!   :refer-all [target-ns] :classes {sym class} :exclude #{target/sym}}}
//!   :java-lang {sym class}}`.
//!   `:interns` maps every top-level `def`/`defn` of `ns` to its Var object
//!   (`(var ns/sym)`, so it is the same Var as elsewhere); `:private` lists the
//!   `defn-` and `^:private` names; `:refers`/`:refer-all` are the explicit
//!   `:require :refer`/`:use` names, with each `:rename` new name mapped to its
//!   original (#1115); `:classes` holds the `:import`ed classes and the
//!   namespace's records; `:exclude` holds the qualified names that wholesale
//!   refers leave out: `:refer-clojure :exclude` and renamed originals. `:java-lang` holds the registered `java.lang`
//!   classes, which every namespace imports implicitly.
//! - `__cljn-record-classes` returns the set of record class values (keywords).
//!
//! The compiled core derives the four maps from this table and caches them.
//! Class values are the fully qualified name symbols, and record classes are
//! their name keywords, as `class` returns them.

use crate::global_defs::match_def;
use crate::host_classes::registry;
use crate::refers::form_refers;
use crate::top_level::{form_ns, match_defn, match_defrecord};
use clojure_syntax::{Form, SForm};
use std::collections::{BTreeMap, BTreeSet};

/// The mappings collected for one namespace, as Clojure source entries.
#[derive(Debug, Default)]
struct NamespaceTable {
    /// `(quote sym) (var ns/sym)` entries of `:interns`.
    interns: BTreeSet<String>,
    /// `(quote sym)` entries of `:private`.
    private: BTreeSet<String>,
    /// `(quote sym) (quote target/sym)` entries of `:refers`.
    refers: BTreeSet<String>,
    /// `(quote target)` entries of `:refer-all`.
    refer_all: BTreeSet<String>,
    /// `(quote Short) class` entries of `:classes`.
    classes: BTreeSet<String>,
    /// `(quote target/name)` entries of `:exclude`: the names a wholesale
    /// refer leaves out, `:refer-clojure :exclude` and renamed originals.
    exclude: BTreeSet<String>,
}

impl NamespaceTable {
    /// The `{:interns ... :classes ...}` source of this namespace.
    fn source(&self) -> String {
        let join = |entries: &BTreeSet<String>| {
            entries
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        };
        format!(
            "{{:interns {{{}}} :private #{{{}}} :refers {{{}}} :refer-all [{}] :classes {{{}}} \
             :exclude #{{{}}}}}",
            join(&self.interns),
            join(&self.private),
            join(&self.refers),
            join(&self.refer_all),
            join(&self.classes),
            join(&self.exclude)
        )
    }

    /// Records the `:refer`, `:use` and `:import` specs of `ns` form `form`.
    fn add_ns_form(&mut self, form: &SForm) {
        let refers = form_refers(form);
        for (name, target) in refers.names {
            self.refers
                .insert(format!("(quote {name}) (quote {target}/{name})"));
        }
        for target in refers.all {
            self.refer_all.insert(format!("(quote {target})"));
        }
        for (target, names) in refers.omitted {
            for name in names {
                self.exclude.insert(format!("(quote {target}/{name})"));
            }
        }
        for (short, class) in refers.imports {
            self.classes
                .insert(format!("(quote {short}) (quote {class})"));
        }
        for (new, (target, original)) in refers.renames {
            self.refers
                .insert(format!("(quote {new}) (quote {target}/{original})"));
            self.exclude.insert(format!("(quote {target}/{original})"));
        }
        for name in refers.core_excludes {
            self.exclude.insert(format!("(quote clojure.core/{name})"));
        }
    }

    /// Records a top-level definition of `name` in namespace `ns`.
    fn add_definition(&mut self, ns: &str, name: &str, private: bool) {
        self.interns
            .insert(format!("(quote {name}) (var {ns}/{name})"));
        if private {
            self.private.insert(format!("(quote {name})"));
        }
    }
}

/// Whether `meta` (a `^` metadata form) marks a definition private: `:private`
/// or a map with `:private true`.
fn meta_marks_private(meta: &Form) -> bool {
    let is_private = |form: &Form| matches!(form, Form::Keyword(k) if k.name == "private");
    match meta {
        Form::Map(pairs) => pairs
            .iter()
            .any(|(k, v)| is_private(&k.node) && matches!(v.node, Form::Bool(true))),
        other => is_private(other),
    }
}

/// Whether the name of definition `form` carries private metadata.
fn name_is_private(name: &Form) -> bool {
    match name {
        Form::Meta { meta, form } => meta_marks_private(&meta.node) || name_is_private(&form.node),
        _ => false,
    }
}

/// Whether definition `form` is private: a `defn-`, or a name with private
/// metadata.
fn is_private(form: &SForm) -> bool {
    let Form::List(items) = form.node.strip_meta() else {
        return false;
    };
    let [head, name, ..] = items.as_slice() else {
        return false;
    };
    matches!(head.node.strip_meta(), Form::Symbol(h) if h.name == "defn-")
        || name_is_private(&name.node)
}

/// The `{(quote ns) {...}}` per-namespace tables of `forms`, without the
/// `ns/name` definitions in `unmapped`.
fn namespace_tables(
    forms: &[SForm],
    unmapped: &BTreeSet<String>,
) -> BTreeMap<String, NamespaceTable> {
    let mut tables: BTreeMap<String, NamespaceTable> = BTreeMap::new();
    let mut ns = String::from("user");
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
            tables.entry(ns.clone()).or_default().add_ns_form(form);
            continue;
        }
        let table = tables.entry(ns.clone()).or_default();
        let defined = match_defn(form)
            .map(|(name, _)| name)
            .or_else(|| match_def(form).map(|decl| decl.name.to_string()));
        if let Some((name, _)) = match_defrecord(form) {
            table.classes.insert(format!("(quote {name}) :{name}"));
        } else if let Some(name) = defined.filter(|n| !unmapped.contains(&format!("{ns}/{n}"))) {
            table.add_definition(&ns, &name, is_private(form));
        }
    }
    tables
}

/// The `{(quote Short) (quote java.lang.Short) ...}` source of the registered
/// classes of package `java.lang` itself.
fn java_lang_source() -> String {
    let entries: BTreeSet<String> = registry()
        .filter_map(|class| {
            let short = class.name.strip_prefix("java.lang.")?;
            (!short.contains('.')).then(|| format!("(quote {short}) (quote {})", class.name))
        })
        .collect();
    format!("{{{}}}", entries.into_iter().collect::<Vec<_>>().join(" "))
}

/// The Clojure source of `__cljn-ns-mapping-table` and `__cljn-record-classes`
/// for `forms`, in namespace `clojure.core`, without the `ns/name` definitions
/// in `unmapped` ([`crate::ns_unmap`]).
pub(crate) fn table_source(forms: &[SForm], unmapped: &BTreeSet<String>) -> String {
    let namespaces: Vec<String> = namespace_tables(forms, unmapped)
        .iter()
        .map(|(ns, table)| format!("(quote {ns}) {}", table.source()))
        .collect();
    let records: BTreeSet<String> = forms
        .iter()
        .filter_map(match_defrecord)
        .map(|(name, _)| format!(":{name}"))
        .collect();
    format!(
        "(defn __cljn-ns-mapping-table [] {{:namespaces {{{}}} :java-lang {}}})\n\
         (defn __cljn-record-classes [] #{{{}}})\n",
        namespaces.join(" "),
        java_lang_source(),
        records.into_iter().collect::<Vec<_>>().join(" ")
    )
}

#[cfg(test)]
#[path = "../tests/unit/ns_mappings/mod.rs"]
mod tests;

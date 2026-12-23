//! Namespace reflection in compiled code: `resolve`, `requiring-resolve`,
//! `find-ns` and `ns-resolve` (issues #266 and #281), `the-ns` and
//! `ns-aliases` (#901), and the namespace mappings and `class?` (#902).
//!
//! Namespaces and vars are fixed at build time. When a program uses one of these
//! forms, [`table_forms`] appends synthesized `clojure.core` functions: a var
//! table mapping every top-level `def`/`defn` symbol `ns/name` to its current value,
//! the set of the program's namespace symbols (plus `user` and `clojure.core`),
//! and each namespace's `require :as` aliases. The forms then lower to lookups in
//! them:
//!
//! - `(resolve s)` / `(requiring-resolve s)`: the value of `s` (an unqualified
//!   symbol resolves in `clojure.core`, as from the JVM's `user` namespace), or nil.
//!   The value itself is returned, not a Var object, so `((resolve 'f))` works but
//!   printing differs; nothing is loaded at run time. Core primitives such as
//!   `inc` are not vars natively and resolve to nil.
//! - `(find-ns s)`: the interned `clojure.lang.Namespace` object of `s` when it
//!   names a program namespace, else nil (#901). `(the-ns x)` returns a Namespace
//!   `x` itself, or finds a symbol's namespace and throws `No namespace: x found`
//!   otherwise.
//! - `(ns-aliases x)`: the `require :as` aliases of namespace `x` (a Namespace or
//!   its symbol), mapping each alias symbol to the target Namespace. `alias` and
//!   `:as-alias` are not recorded.
//! - `(ns-interns x)`, `(ns-publics x)`, `(ns-refers x)` and `(ns-map x)` (#902):
//!   the mappings of namespace `x` from the table of [`crate::ns_mappings`], with
//!   Var objects for definitions and class values for imports and records.
//!   `(class? x)` holds for class values: an unqualified dotted symbol whose last
//!   segment is capitalized, or the name keyword of a program record.
//! - `Class/forName` (#907) and constructor reflection (#933) are interop calls
//!   that read the class and constructor tables of [`crate::class_names`], which
//!   these functions include.
//!
//! They are special forms, so they cannot be passed as values. Programs that do not
//! use them get no table.

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::class_names::BuildClasses;
use crate::global_defs::match_def;
use crate::primitives::unsupported;
use crate::top_level::{form_aliases, form_ns, match_defn};
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use std::collections::{BTreeMap, BTreeSet};

/// The reflection forms, which trigger the synthesized table; the analyzer lowers
/// each one through [`Analyzer::analyze_reflection`].
pub(crate) const REFLECTION_FORMS: [&str; 11] = [
    "resolve",
    "requiring-resolve",
    "find-ns",
    "ns-resolve",
    "the-ns",
    "ns-aliases",
    "ns-interns",
    "ns-publics",
    "ns-refers",
    "ns-map",
    "class?",
];

/// Whether `form` contains a symbol naming a reflection form.
fn uses_reflection(form: &SForm) -> bool {
    match form.node.strip_meta() {
        Form::Symbol(n) => {
            ((n.ns.is_none() || n.ns.as_deref() == Some("clojure.core"))
                && REFLECTION_FORMS.contains(&n.name.as_str()))
                || crate::class_names::uses_class_tables(n)
        }
        Form::List(items) | Form::Vector(items) | Form::Set(items) => {
            items.iter().any(uses_reflection)
        }
        Form::Map(pairs) => pairs
            .iter()
            .any(|(k, v)| uses_reflection(k) || uses_reflection(v)),
        _ => false,
    }
}

/// The `{(quote ns) {(quote alias) (quote target) ...} ...}` source of the
/// `require :as` aliases of each namespace form in `forms` (#901), and of the
/// top-level `alias` calls that the reader also honors, for the namespace
/// they follow (#1127). A require without `:as` names its namespace by
/// itself and is not an alias.
fn alias_table_source(forms: &[SForm]) -> String {
    let mut table: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut current = String::from("user");
    for form in forms {
        let aliases = match form_ns(form) {
            Some(ns) => {
                current = ns;
                form_aliases(form)
            }
            None => match clojure_reader::top_level_aliases(form) {
                aliases if aliases.is_empty() => continue,
                aliases => aliases,
            },
        };
        let entries = table.entry(current.clone()).or_default();
        for (alias, target) in aliases {
            if alias != target {
                entries.insert(format!("(quote {alias}) (quote {target})"));
            }
        }
    }
    let namespaces: Vec<String> = table
        .iter()
        .map(|(ns, entries)| {
            let pairs: Vec<&str> = entries.iter().map(String::as_str).collect();
            format!("(quote {ns}) {{{}}}", pairs.join(" "))
        })
        .collect();
    format!("{{{}}}", namespaces.join(" "))
}

/// The Clojure source of the synthesized table functions for `forms`, without
/// the `ns/name` definitions in `unmapped` ([`crate::ns_unmap`]).
fn table_source(forms: &[SForm], unmapped: &BTreeSet<String>) -> String {
    let mut namespace = String::from("user");
    let mut namespaces: BTreeSet<String> = ["user", "clojure.core"].map(String::from).into();
    let mut vars: BTreeSet<String> = BTreeSet::new();
    for form in forms {
        if let Some(ns) = form_ns(form) {
            namespaces.insert(ns.clone());
            namespace = ns;
        } else if let Some((name, _)) = match_defn(form) {
            vars.insert(format!("{namespace}/{name}"));
        } else if let Some(decl) = match_def(form) {
            vars.insert(format!("{namespace}/{}", decl.name));
        }
    }
    vars.retain(|var| !unmapped.contains(var));
    let entries: Vec<String> = vars.iter().map(|v| format!("(quote {v}) {v}")).collect();
    let names: Vec<String> = namespaces.iter().map(|n| format!("(quote {n})")).collect();
    format!(
        "(ns clojure.core)\n(defn __cljn-var-table [] {{{}}})\n(defn __cljn-namespaces [] #{{{}}})\n\
         (defn __cljn-ns-alias-table [] {})\n{}",
        entries.join(" "),
        names.join(" "),
        alias_table_source(forms),
        crate::ns_mappings::table_source(forms, unmapped)
    )
}

/// The synthesized top-level forms for `forms`, whose `deftype`s and emulated
/// JDK classes `classes` describes and whose `ns/name` definitions in `unmapped`
/// are left out, or none when no form uses reflection or `Class/forName`.
pub(crate) fn table_forms(
    forms: &[SForm],
    classes: &BuildClasses<'_>,
    unmapped: &BTreeSet<String>,
) -> Vec<SForm> {
    if !forms.iter().any(uses_reflection) {
        return Vec::new();
    }
    let source = table_source(forms, unmapped) + &crate::class_names::table_source(forms, classes);
    // INVARIANT: the source is built from symbols and class names the reader
    // produced or the registry holds.
    clojure_reader::read_all(0, &source).expect("synthesized reflection table reads")
}

/// The template of mapping form `name` (`ns-map`, `ns-interns`, `ns-publics` or
/// `ns-refers`, #902): the compiled-core function `__cljn-<name>-of` of the
/// argument's Namespace and the mapping table function, which it calls once and
/// caches.
fn mapping_template(name: &str) -> &'static str {
    match name {
        "ns-interns" => "(clojure.core/__cljn-ns-interns-of (clojure.core/__cljn-the-ns __cljn_arg (clojure.core/__cljn-namespaces)) clojure.core/__cljn-ns-mapping-table)",
        "ns-publics" => "(clojure.core/__cljn-ns-publics-of (clojure.core/__cljn-the-ns __cljn_arg (clojure.core/__cljn-namespaces)) clojure.core/__cljn-ns-mapping-table)",
        "ns-refers" => "(clojure.core/__cljn-ns-refers-of (clojure.core/__cljn-the-ns __cljn_arg (clojure.core/__cljn-namespaces)) clojure.core/__cljn-ns-mapping-table)",
        _ => "(clojure.core/__cljn-ns-map-of (clojure.core/__cljn-the-ns __cljn_arg (clojure.core/__cljn-namespaces)) clojure.core/__cljn-ns-mapping-table)",
    }
}

/// Replaces the placeholder symbol `__cljn_arg` in `template` by `arg`.
fn substitute(template: SForm, arg: &SForm) -> SForm {
    let span = template.span;
    let node = match template.node {
        Form::Symbol(n) if n.ns.is_none() && n.name == "__cljn_arg" => return arg.clone(),
        Form::List(items) => Form::List(items.into_iter().map(|f| substitute(f, arg)).collect()),
        Form::Vector(items) => {
            Form::Vector(items.into_iter().map(|f| substitute(f, arg)).collect())
        }
        other => other,
    };
    Spanned::new(node, span)
}

impl Analyzer<'_> {
    /// Lowers `(resolve s)`, `(requiring-resolve s)`, `(find-ns s)`, `(the-ns x)`,
    /// `(ns-aliases x)`, a namespace mapping form or `(class? x)`.
    ///
    /// # Errors
    ///
    /// Returns E0100 for a wrong argument count; analysis errors propagate.
    pub(crate) fn analyze_reflection(
        &mut self,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        if name == "ns-resolve" {
            return self.analyze_ns_resolve(args, span);
        }
        let [arg] = args else {
            return Err(unsupported(format!("{name} requer um argumento"), span));
        };
        let template = match name {
            "find-ns" => "(let [s __cljn_arg] (if (clojure.core/contains? (clojure.core/__cljn-namespaces) s) (clojure.core/__cljn-namespace s) nil))",
            "the-ns" => "(clojure.core/__cljn-the-ns __cljn_arg (clojure.core/__cljn-namespaces))",
            "ns-aliases" => "(clojure.core/__cljn-ns-aliases-of (clojure.core/__cljn-the-ns __cljn_arg (clojure.core/__cljn-namespaces)) (clojure.core/__cljn-ns-alias-table))",
            "ns-interns" | "ns-publics" | "ns-refers" | "ns-map" => mapping_template(name),
            "class?" => "(clojure.core/__cljn-class-value? __cljn_arg (clojure.core/__cljn-record-classes))",
            _ => "(clojure.core/get (clojure.core/__cljn-var-table) (let [s __cljn_arg] (if (clojure.core/namespace s) s (clojure.core/symbol \"clojure.core\" (clojure.core/name s)))))",
        };
        // INVARIANT: the templates above are fixed, valid forms.
        let form = clojure_reader::read_all(span.source, template)
            .expect("reflection template reads")
            .remove(0);
        self.analyze(&substitute(form, arg), false)
    }
}

impl Analyzer<'_> {
    /// Lowers `(ns-resolve ns sym)`: `sym` qualified by `ns` when unqualified, then
    /// `clojure.core`, as names referred into a namespace would resolve.
    ///
    /// # Errors
    ///
    /// Returns E0100 for a wrong argument count; analysis errors propagate.
    fn analyze_ns_resolve(&mut self, args: &[SForm], span: Span) -> Result<Ast, Diagnostic> {
        let [ns, sym] = args else {
            return Err(unsupported("ns-resolve requer namespace e símbolo", span));
        };
        let template = "(let [n __cljn_arg s __cljn_sym t (clojure.core/__cljn-var-table) v (clojure.core/get t (if (clojure.core/namespace s) s (clojure.core/symbol (clojure.core/name (clojure.core/ns-name n)) (clojure.core/name s))))] (if (clojure.core/nil? v) (clojure.core/get t (clojure.core/symbol \"clojure.core\" (clojure.core/name s))) v))";
        // INVARIANT: the template above is a fixed, valid form.
        let form = clojure_reader::read_all(span.source, template)
            .expect("ns-resolve template reads")
            .remove(0);
        let with_sym = substitute_named(form, "__cljn_sym", sym);
        self.analyze(&substitute(with_sym, ns), false)
    }
}

/// Replaces the placeholder symbol `placeholder` in `template` by `arg`.
fn substitute_named(template: SForm, placeholder: &str, arg: &SForm) -> SForm {
    let span = template.span;
    let node = match template.node {
        Form::Symbol(n) if n.ns.is_none() && n.name == placeholder => return arg.clone(),
        Form::List(items) => Form::List(
            items
                .into_iter()
                .map(|f| substitute_named(f, placeholder, arg))
                .collect(),
        ),
        Form::Vector(items) => Form::Vector(
            items
                .into_iter()
                .map(|f| substitute_named(f, placeholder, arg))
                .collect(),
        ),
        other => other,
    };
    Spanned::new(node, span)
}

#[cfg(test)]
#[path = "../tests/unit/reflection/mod.rs"]
mod tests;

//! Namespace reflection in compiled code: `resolve`, `requiring-resolve`,
//! `find-ns` and `ns-resolve` (issues #266 and #281), `the-ns` and
//! `ns-aliases` (#901), and the namespace mappings and `class?` (#902).
//!
//! Namespaces and vars are fixed at build time. When a program uses one of these
//! forms, [`table_forms`] appends synthesized `clojure.core` functions: the set
//! of the program's namespace symbols (plus `user` and `clojure.core`), each
//! namespace's `require :as` aliases and the namespace mapping table of
//! [`crate::ns_mappings`]. The forms then lower to lookups in them:
//!
//! - `(resolve s)` / `(requiring-resolve s)` / `(ns-resolve ns s)` (#1115): the
//!   Var or class value `s` names in the namespace where the call is compiled
//!   (or `ns`), as `__cljn-resolve-in` looks it up: an unqualified symbol in
//!   the namespace's `ns-map` (its definitions, refers, renames and
//!   clojure.core without the excluded names), a qualified one through the
//!   namespace's aliases; a `clojure.core` macro the lookup misses gives its
//!   macro Var (#1301); or nil. Nothing is loaded at run time. Core
//!   primitives such as `inc` are not vars natively: a literal `(resolve
//!   'inc)` gives the Var of [`Analyzer::primitive_var_form`] (#1355), and a
//!   symbol computed at run time resolves to nil.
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
//! - `(require spec...)` called at run time (#1288): nothing is loaded; the
//!   call lowers to `__cljn-require`, which returns nil when each named
//!   namespace is in the build and throws the JVM's
//!   `java.io.FileNotFoundException` "Could not locate ..." otherwise.
//! - `Class/forName` (#907) and constructor reflection (#933) are interop calls
//!   that read the class and constructor tables of [`crate::class_names`], which
//!   these functions include.
//!
//! They are special forms, so they cannot be passed as values. Programs that do not
//! use them get no table.

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::class_names::BuildClasses;
use crate::primitives::unsupported;
use crate::top_level::{form_aliases, form_ns};
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::{BTreeMap, BTreeSet};

/// The reflection forms, which trigger the synthesized table; the analyzer lowers
/// each one through [`Analyzer::analyze_reflection`].
pub(crate) const REFLECTION_FORMS: [&str; 12] = [
    "require",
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
    let mut namespaces: BTreeSet<String> = ["user", "clojure.core"].map(String::from).into();
    namespaces.extend(forms.iter().filter_map(form_ns));
    let names: Vec<String> = namespaces.iter().map(|n| format!("(quote {n})")).collect();
    format!(
        "(ns clojure.core)\n(defn __cljn-namespaces [] #{{{}}})\n\
         (defn __cljn-ns-alias-table [] {})\n{}",
        names.join(" "),
        alias_table_source(forms),
        crate::ns_mappings::table_source(forms, unmapped)
    )
}

/// Validates declarations before synthesizing the namespace reflection tables.
pub(crate) fn checked_table_forms(
    forms: &[SForm],
    classes: &BuildClasses<'_>,
    unmapped: &BTreeSet<String>,
) -> Result<Vec<SForm>, Diagnostic> {
    use clojure_expand::namespace_decl::{check_alias, declared_aliases, libspecs};
    let mut current = String::from("user");
    let mut namespaces = BTreeMap::<String, std::collections::HashMap<String, String>>::new();
    for form in forms {
        let diagnosed = |message| Diagnostic::error("E0100", message).with_span(form.span);
        let aliases = if let Some(ns) = form_ns(form) {
            current = ns;
            let Form::List(items) = form.node.strip_meta() else {
                continue;
            };
            declared_aliases(&libspecs(&items[2..]))
                .map_err(diagnosed)?
                .into_iter()
                .collect()
        } else {
            clojure_reader::top_level_aliases(form)
        };
        if aliases.is_empty() {
            continue;
        }
        let known = namespaces.entry(current.clone()).or_default();
        for (alias, target) in aliases {
            check_alias(known, &alias, &target).map_err(diagnosed)?;
            known.insert(alias, target);
        }
    }
    Ok(table_forms(forms, classes, unmapped))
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

/// `(clojure.core/__cljn-require [args...] (clojure.core/__cljn-namespaces))`,
/// the run-time check of the libspecs `args` of a `require` call (#1288).
fn require_call(args: &[SForm], span: Span) -> SForm {
    let core = |name: &str| Spanned::new(Form::Symbol(Name::qualified("clojure.core", name)), span);
    let namespaces = Spanned::new(Form::List(vec![core("__cljn-namespaces")]), span);
    let specs = Spanned::new(Form::Vector(args.to_vec()), span);
    Spanned::new(
        Form::List(vec![core("__cljn-require"), specs, namespaces]),
        span,
    )
}

/// The symbol of the quoted-symbol form `(quote sym)`, or `None`.
fn quoted_symbol(form: &SForm) -> Option<&Name> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    match items.as_slice() {
        [quote, operand] if matches!(&quote.node, Form::Symbol(q) if q.ns.is_none() && q.name == "quote") => {
            match operand.node.strip_meta() {
                Form::Symbol(name) => Some(name),
                _ => None,
            }
        }
        _ => None,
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
    /// Lowers `(resolve s)`, `(resolve env s)`, `(ns-resolve ns s)`,
    /// `(ns-resolve ns env s)`, `(requiring-resolve s)`, `(find-ns s)`, `(the-ns x)`,
    /// `(ns-aliases x)`, a namespace mapping form, `(class? x)` or a run-time
    /// `(require spec...)`.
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
        match (name, args) {
            ("resolve", [env, sym]) => {
                let resolved = with_env(env, sym, |s| core_call("resolve", vec![s], span), span);
                return self.analyze(&resolved, false);
            }
            ("ns-resolve", [ns, env, sym]) => {
                let call = |s| core_call("ns-resolve", vec![ns.clone(), s], span);
                return self.analyze(&with_env(env, sym, call, span), false);
            }
            ("ns-resolve", _) => return self.analyze_ns_resolve(args, span),
            ("require", _) => return self.analyze(&require_call(args, span), false),
            _ => {}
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
            _ => {
                // A literal core primitive resolves to its Var (#1355).
                if let Some(var) = quoted_symbol(arg).and_then(|s| self.primitive_var_form(s, span)) {
                    return self.analyze(&var, false);
                }
                let ns = current_ns_form(&self.cur_ns, span);
                let macros = self.current_macro_table(span);
                return self.analyze_resolve_in(&ns, arg, &macros, span);
            }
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
        let macros = crate::runtime_macroexpand::macro_resolution_table(
            &clojure_expand::NsEnv::default(),
            &[],
            span,
        );
        self.analyze_resolve_in(ns, sym, &macros, span)
    }

    /// The core macro table of `resolve` in the current namespace, with its
    /// `:refer-clojure` exclusions and renames (#1301).
    fn current_macro_table(&self, span: Span) -> SForm {
        let refers = self.refers.get(&self.cur_ns);
        let env = refers.map(|r| r.core_env.clone()).unwrap_or_default();
        let renames: Vec<(&str, &str)> = refers
            .into_iter()
            .flat_map(|r| r.renames.iter())
            .filter(|(_, (ns, _))| ns == "clojure.core")
            .map(|(new, (_, original))| (new.as_str(), original.as_str()))
            .collect();
        crate::runtime_macroexpand::macro_resolution_table(&env, &renames, span)
    }

    /// Lowers the resolution of symbol form `sym` in namespace form `ns`, a
    /// Namespace or its symbol, to the compiled-core `__cljn-resolve-in` over
    /// the mapping and alias tables (#1115) and the core macro table form
    /// `macros` (#1301). `ns-resolve` uses the table of a namespace without
    /// `:refer-clojure` changes, whatever namespace `ns` names.
    ///
    /// # Errors
    ///
    /// Analysis errors of `ns` and `sym` propagate.
    fn analyze_resolve_in(
        &mut self,
        ns: &SForm,
        sym: &SForm,
        macros: &SForm,
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let template = "(clojure.core/__cljn-resolve-in (clojure.core/__cljn-the-ns __cljn_arg (clojure.core/__cljn-namespaces)) __cljn_sym clojure.core/__cljn-ns-mapping-table (clojure.core/__cljn-ns-alias-table) __cljn_macros)";
        // INVARIANT: the template above is a fixed, valid form.
        let form = clojure_reader::read_all(span.source, template)
            .expect("ns-resolve template reads")
            .remove(0);
        let with_macros = substitute_named(form, "__cljn_macros", macros);
        let with_sym = substitute_named(with_macros, "__cljn_sym", sym);
        self.analyze(&substitute(with_sym, ns), false)
    }
}

/// `(let* [env# env sym# sym] (if (contains? env# sym#) nil (resolve sym#)))`
/// at `span`, with `resolve` building the call on the symbol local, for the
/// JVM's `(resolve env sym)` and `(ns-resolve ns env sym)`, which give nil for a
/// symbol that the local environment `env` holds (#1300). The `env` and `sym`
/// forms are evaluated once, in order, before the call's other operand, which
/// differs from the JVM's order for `ns-resolve` only when evaluating `ns` has
/// side effects.
fn with_env(env: &SForm, sym: &SForm, resolve: impl FnOnce(SForm) -> SForm, span: Span) -> SForm {
    let form = |node| Spanned::new(node, span);
    let env_local = || form(Form::sym("__cljn_resolve_env"));
    let sym_local = || form(Form::sym("__cljn_resolve_sym"));
    let bindings = vec![env_local(), env.clone(), sym_local(), sym.clone()];
    let test = core_call("contains?", vec![env_local(), sym_local()], span);
    let branch = form(Form::List(vec![
        form(Form::sym("if")),
        test,
        form(Form::Nil),
        resolve(sym_local()),
    ]));
    form(Form::List(vec![
        form(Form::sym("let*")),
        form(Form::Vector(bindings)),
        branch,
    ]))
}

/// `(clojure.core/name args...)` at `span`.
fn core_call(name: &str, args: Vec<SForm>, span: Span) -> SForm {
    let head = Spanned::new(Form::Symbol(Name::qualified("clojure.core", name)), span);
    Spanned::new(Form::List([vec![head], args].concat()), span)
}

/// The form `(quote ns)` naming namespace `ns`, where a `resolve` call is
/// compiled.
fn current_ns_form(ns: &str, span: Span) -> SForm {
    let form = |node| Spanned::new(node, span);
    form(Form::List(vec![
        form(Form::sym("quote")),
        form(Form::sym(ns)),
    ]))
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

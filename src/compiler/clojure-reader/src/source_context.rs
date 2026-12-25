//! Derives snapshots from literal top-level namespace and Var declarations.
//!
//! This source-file policy neither evaluates forms nor loads namespaces/classes.
//! Literal aliases, named refers, imports and core exclusions/renames are visible
//! to later forms, from `:require` and from `:use` (`:as`, `:only`; #1256). So is a top-level `(alias 'a 'ns.name)` call with quoted
//! symbols, also inside a top-level `do`, `try` (its body, `catch` and
//! `finally`), `when` or `when-not` (#1127), and the `:as` of a top-level
//! `(require '[lib :as a])` there (#1311) or in a load-time expression
//! (#1354), as the JVM reads and evaluates a file form by form. Other dynamic declarations and `:refer :all` require
//! evaluation and are deliberately outside this reader boundary.

use crate::Resolver;
use clojure_syntax::{Form, Name, SForm};
use std::collections::BTreeMap;

/// Returns the snapshot after a supported static top-level declaration.
pub(super) fn after_form(
    form: &SForm,
    current: &Resolver,
    namespaces: &mut BTreeMap<String, Resolver>,
) -> Option<Resolver> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let aliases = top_level_aliases(form);
    if !aliases.is_empty() {
        let resolver = aliases
            .into_iter()
            .fold(current.clone(), |resolver, (alias, ns)| {
                resolver.with_alias(alias, ns)
            });
        namespaces.insert(resolver.current_namespace().to_string(), resolver.clone());
        return Some(resolver);
    }
    let Form::Symbol(head) = items.first()?.node.strip_meta() else {
        return None;
    };
    if head.ns.is_some() {
        return None;
    }
    let Form::Symbol(name) = items.get(1)?.node.strip_meta() else {
        return None;
    };
    let resolver = if head.name == "ns" {
        let namespace = name.to_string();
        let mut snapshot = namespaces
            .get(&namespace)
            .cloned()
            .unwrap_or_else(|| current.fresh_namespace(&namespace));
        for clause in items.iter().skip(2) {
            let Form::List(parts) = clause.node.strip_meta() else {
                continue;
            };
            let Some(Form::Keyword(kind)) = parts.first().map(|f| f.node.strip_meta()) else {
                continue;
            };
            if kind.ns.is_some() {
                continue;
            }
            match kind.name.as_str() {
                // A `:use` libspec gives its `:as` alias and its `:only`
                // names as `:require` gives `:as` and `:refer` (#1256).
                "require" | "use" => {
                    let refers = Refers::of(&kind.name);
                    for spec in &parts[1..] {
                        snapshot = require(spec, ("", refers), snapshot);
                    }
                }
                "import" => {
                    for spec in &parts[1..] {
                        snapshot = import(spec, snapshot);
                    }
                }
                "refer-clojure" => {
                    // The JVM takes any sequential collection of symbols (#871).
                    if let Some(Form::Vector(excluded) | Form::List(excluded)) =
                        option(&parts[1..], "exclude")
                    {
                        for name in excluded {
                            if let Form::Symbol(name) = name.node.strip_meta() {
                                snapshot = snapshot.without_var(name);
                            }
                        }
                    }
                    if let Some(Form::Map(renamed)) = option(&parts[1..], "rename") {
                        for (from, to) in renamed {
                            if let (Form::Symbol(from), Form::Symbol(to)) =
                                (from.node.strip_meta(), to.node.strip_meta())
                            {
                                if let Some(identity) = snapshot.resolve_var(from).cloned() {
                                    snapshot =
                                        snapshot.without_var(from).with_var(to.clone(), identity);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        snapshot
    } else if matches!(
        head.name.as_str(),
        "def" | "defn" | "defn-" | "defmacro" | "defonce" | "defmulti"
    ) && name.ns.is_none()
    {
        current.clone().with_var(
            name.clone(),
            Name::qualified(current.current_namespace(), &name.name),
        )
    } else {
        return None;
    };
    // INVARIANT: namespace history contains independent owned snapshots.
    namespaces.insert(resolver.current_namespace().to_string(), resolver.clone());
    Some(resolver)
}

/// The `(alias, namespace)` pairs of the top-level `(alias 'a 'ns.name)`
/// calls in `form` and of the `:as` and `:as-alias` options of its top-level
/// `require` libspecs (#1311): the form itself, or one nested in the body of
/// a `do`, `try` (with its `catch` and `finally` clauses), `when` or
/// `when-not`. Arguments other than quoted simple symbols, and libspecs other
/// than quoted vectors, are skipped (#1127).
pub fn top_level_aliases(form: &SForm) -> Vec<(String, String)> {
    let aliases = top_level_calls(form, "alias", Reach::Body)
        .into_iter()
        .filter_map(alias_call);
    let required = top_level_requires(form);
    aliases
        .chain(required.iter().flat_map(libspec_aliases))
        .collect()
}

/// The libspecs of the top-level `(require 'spec ...)` calls in `form`,
/// found as [`top_level_aliases`] finds `alias` calls and also, outside any
/// `fn`, in the value of a `def` and in `and`, `or`, `if` and `let` (#1354),
/// each without its quote: `lib` or `[lib & options]`. A call that also passes an unquoted
/// argument, such as a computed libspec, is evaluated only at run time, so
/// none of its libspecs is returned (#1311).
pub fn top_level_requires(form: &SForm) -> Vec<SForm> {
    top_level_calls(form, "require", Reach::LoadTime)
        .into_iter()
        .filter_map(|args| {
            args.iter()
                .filter_map(require_argument)
                .collect::<Option<Vec<_>>>()
        })
        .flatten()
        .collect()
}

/// `Some` of the libspec that `require` argument `arg` quotes, or
/// `Some(None)` for an argument known only at run time, which leaves the
/// call to run time; `None` for a flag keyword such as `:reload`, which names
/// no libspec and is skipped.
fn require_argument(arg: &SForm) -> Option<Option<SForm>> {
    match arg.node.strip_meta() {
        Form::Keyword(_) => None,
        _ => Some(quoted(arg)),
    }
}

/// Which nested calls [`top_level_calls`] finds.
#[derive(Clone, Copy, PartialEq)]
enum Reach {
    /// Calls in the body of a top-level `do`, `try` (with its `catch` and
    /// `finally`), `when` or `when-not`.
    Body,
    /// Those and the calls that also run when the form loads: in the value
    /// of a `def`, an operand of `and`, `or` and `if`, or a binding value or
    /// the body of `let` (#1354).
    LoadTime,
}

/// The argument lists of the calls of `clojure.core` function `name` that
/// `form` makes at top level: `form` itself, or a nested call that `reach`
/// covers. A function body runs later, so calls inside `fn` are not found.
fn top_level_calls<'f>(form: &'f SForm, name: &str, reach: Reach) -> Vec<&'f [SForm]> {
    let Form::List(items) = form.node.strip_meta() else {
        return Vec::new();
    };
    let Some(Form::Symbol(head)) = items.first().map(|f| f.node.strip_meta()) else {
        return Vec::new();
    };
    if head.ns.as_deref().is_some_and(|ns| ns != "clojure.core") {
        return Vec::new();
    }
    if head.name == name {
        return vec![&items[1..]];
    }
    load_time_operands(&head.name, items, reach)
        .into_iter()
        .flat_map(|item| top_level_calls(item, name, reach))
        .collect()
}

/// The operands of the list `items`, headed by core form `head`, that run
/// when it runs at load time and `reach` covers; none for another head.
fn load_time_operands<'f>(head: &str, items: &'f [SForm], reach: Reach) -> Vec<&'f SForm> {
    let rest = |from: usize| items.get(from..).unwrap_or_default().iter();
    let deep = reach == Reach::LoadTime;
    match head {
        "do" | "try" | "finally" => rest(1).collect(),
        "when" | "when-not" => rest(2).collect(),
        "catch" => rest(3).collect(),
        "and" | "or" | "if" if deep => rest(1).collect(),
        "def" if deep => rest(2).collect(),
        "let" | "let*" if deep => binding_values(items.get(1)).chain(rest(2)).collect(),
        _ => Vec::new(),
    }
}

/// The value forms of binding vector `bindings`: every second item.
fn binding_values(bindings: Option<&SForm>) -> impl Iterator<Item = &SForm> {
    let values = match bindings.map(|form| form.node.strip_meta()) {
        Some(Form::Vector(pairs)) => pairs.as_slice(),
        _ => &[],
    };
    values.iter().skip(1).step_by(2)
}

/// The form that `(quote form)` quotes, else `None`.
fn quoted(form: &SForm) -> Option<SForm> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    match items.as_slice() {
        [quote, quoted] if quote.node.strip_meta() == &Form::sym("quote") => Some(quoted.clone()),
        _ => None,
    }
}

/// The `(alias, namespace)` pairs of the `:as` and `:as-alias` options of
/// libspec vector `spec`; none for a symbol or a prefix list.
fn libspec_aliases(spec: &SForm) -> Vec<(String, String)> {
    let Form::Vector(parts) = spec.node.strip_meta() else {
        return Vec::new();
    };
    let Some(Form::Symbol(target)) = parts.first().map(|f| f.node.strip_meta()) else {
        return Vec::new();
    };
    if is_prefix_vector(parts) || target.ns.is_some() {
        return Vec::new();
    }
    ["as", "as-alias"]
        .into_iter()
        .filter_map(|key| match option(&parts[1..], key) {
            Some(Form::Symbol(alias)) if alias.ns.is_none() => {
                Some((alias.name.clone(), target.name.clone()))
            }
            _ => None,
        })
        .collect()
}

/// The pair of `(alias 'a 'ns.name)` arguments `args`, when both are quoted
/// simple symbols.
fn alias_call(args: &[SForm]) -> Option<(String, String)> {
    let [alias, namespace] = args else {
        return None;
    };
    Some((quoted_symbol(alias)?, quoted_symbol(namespace)?))
}

/// The name of `form` when it is `(quote sym)` with a simple `sym`.
fn quoted_symbol(form: &SForm) -> Option<String> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    match items.as_slice() {
        [quote, symbol] => match (quote.node.strip_meta(), symbol.node.strip_meta()) {
            (Form::Symbol(q), Form::Symbol(name)) if q.ns.is_none() && q.name == "quote" => {
                name.ns.is_none().then(|| name.name.clone())
            }
            _ => None,
        },
        _ => None,
    }
}

/// The value after keyword option `key` in a libspec.
fn option<'a>(parts: &'a [SForm], key: &str) -> Option<&'a Form> {
    parts.windows(2).find_map(|pair| {
        matches!(pair[0].node.strip_meta(), Form::Keyword(k) if k.ns.is_none() && k.name == key)
            .then(|| pair[1].node.strip_meta())
    })
}

/// Whether libspec vector `parts` is a prefix list `[prefix lib...]`, as
/// `clojure.core/require` decides: its second element is neither absent nor
/// an option keyword (#872).
fn is_prefix_vector(parts: &[SForm]) -> bool {
    parts
        .get(1)
        .is_some_and(|second| !matches!(second.node.strip_meta(), Form::Keyword(_)))
}

/// The libspec option that names the referred vars of an `ns` clause:
/// `:refer` in `:require`, `:only` in `:use`.
#[derive(Clone, Copy)]
struct Refers(&'static str);

impl Refers {
    /// The option of the clause named `clause` (`require` or `use`).
    fn of(clause: &str) -> Self {
        Refers(if clause == "use" { "only" } else { "refer" })
    }
}

/// Records each libspec of prefix list `parts`, `(prefix lib...)` or
/// `[prefix lib...]`, under the namespace `prefix` + `prefix.`.
fn require_prefixed(
    parts: &[SForm],
    (prefix, refers): (&str, Refers),
    mut resolver: Resolver,
) -> Resolver {
    if let Some(Form::Symbol(namespace)) = parts.first().map(|f| f.node.strip_meta()) {
        let prefix = format!("{prefix}{namespace}.");
        for spec in &parts[1..] {
            resolver = require(spec, (&prefix, refers), resolver);
        }
    }
    resolver
}

/// Records the aliases (`:as`, `:as-alias`) and referred names (`:refer` or
/// `:only` as `refers` says, with `:rename`) of a libspec, including prefix
/// lists.
fn require(form: &SForm, (prefix, refers): (&str, Refers), mut resolver: Resolver) -> Resolver {
    match form.node.strip_meta() {
        Form::Vector(parts) if is_prefix_vector(parts) => {
            return require_prefixed(parts, (prefix, refers), resolver)
        }
        Form::Vector(parts) => {
            let Some(Form::Symbol(target)) = parts.first().map(|f| f.node.strip_meta()) else {
                return resolver;
            };
            let namespace = format!("{prefix}{target}");
            for key in ["as", "as-alias"] {
                if let Some(Form::Symbol(alias)) = option(&parts[1..], key) {
                    if alias.ns.is_none() {
                        resolver = resolver.with_alias(&alias.name, &namespace);
                    }
                }
            }
            // A list of names refers them as a vector does (#1269).
            if let Some(Form::Vector(names) | Form::List(names)) = option(&parts[1..], refers.0) {
                for name in names {
                    let Form::Symbol(original) = name.node.strip_meta() else {
                        continue;
                    };
                    let renamed = match option(&parts[1..], "rename") {
                        Some(Form::Map(pairs)) => pairs.iter().find_map(|(from, to)| {
                            if from.node.strip_meta() == &name.node {
                                if let Form::Symbol(to) = to.node.strip_meta() {
                                    return Some(to);
                                }
                            }
                            None
                        }),
                        _ => None,
                    };
                    resolver = resolver.with_var(
                        renamed.unwrap_or(original).clone(),
                        Name::qualified(&namespace, &original.name),
                    );
                }
            }
        }
        Form::List(parts) => return require_prefixed(parts, (prefix, refers), resolver),
        _ => {}
    }
    resolver
}

/// Records the classes of an `:import` spec: a qualified class name or a
/// package list.
fn import(form: &SForm, mut resolver: Resolver) -> Resolver {
    match form.node.strip_meta() {
        Form::Symbol(class) => {
            if let Some((_, local)) = class.name.rsplit_once('.') {
                resolver = resolver.with_class(Name::simple(local), class.clone());
            }
        }
        Form::List(parts) | Form::Vector(parts) => {
            if let Some(Form::Symbol(package)) = parts.first().map(|f| f.node.strip_meta()) {
                for class in &parts[1..] {
                    if let Form::Symbol(class) = class.node.strip_meta() {
                        resolver = resolver
                            .with_class(class.clone(), Name::simple(format!("{package}.{class}")));
                    }
                }
            }
        }
        _ => {}
    }
    resolver
}

#[cfg(test)]
#[path = "../tests/unit/source_context/mod.rs"]
mod tests;

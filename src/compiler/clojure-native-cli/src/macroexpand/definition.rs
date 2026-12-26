//! Syntax of the top-level forms the expander recognizes; the `defmacro`
//! grammar is [`clojure_expand::defmacro`].
//!
//! These helpers only inspect forms; evaluation lives in the parent module.

use clojure_syntax::{Form, Name, SForm};

pub(super) use clojure_expand::defmacro::{macro_arity, marked_private, parse_defmacro};

/// The namespace named by a top-level `(ns name ...)` form.
pub(super) fn declared_namespace(form: &SForm) -> Option<String> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    if !head_is(form, &["ns"]) {
        return None;
    }
    match items.get(1)?.node.strip_meta() {
        Form::Symbol(name) => Some(name.to_string()),
        _ => None,
    }
}

/// Whether `form` is a list headed by one of `names`, optionally `clojure.core/`-qualified.
pub(super) fn head_is(form: &SForm, names: &[&str]) -> bool {
    let Form::List(items) = form.node.strip_meta() else {
        return false;
    };
    matches!(
        items.first().map(|head| head.node.strip_meta()),
        Some(Form::Symbol(name))
            if clojure_expand::builtin_name(name).is_some_and(|builtin| names.contains(&builtin))
    )
}

/// Whether a list is a form whose operands are never expanded: `quote`, or an
/// `ns` declaration, whose clauses are data, so `(:refer-clojure :exclude
/// (update))` is no call of a macro `update` (#871).
pub(super) fn head_is_unexpanded(items: &[SForm]) -> bool {
    match items.first().map(|head| head.node.strip_meta()) {
        Some(Form::Symbol(Name { ns: None, name })) => name == "quote" || name == "ns",
        Some(Form::Symbol(Name { ns: Some(ns), name })) => ns == "clojure.core" && name == "ns",
        _ => false,
    }
}

/// The defined name of a `def`/`defn` form, for diagnostics.
pub(super) fn definition_name(form: &SForm) -> String {
    match &form.node {
        Form::List(items) => items
            .get(1)
            .map(|name| name.node.to_string())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// Heads of the top-level forms a macro namespace's interpreter evaluates, so
/// later macro bodies and helpers can use them: definitions, the methods of a
/// multimethod (#1090), protocols with their extensions (#1224), the
/// unbound Vars of `declare`, which `.isBound` can inspect (#1266), and the
/// types a macro may construct (#1267).
pub(super) const DEFINITION_HEADS: [&str; 13] = [
    "def",
    "defn",
    "defn-",
    "defmulti",
    "defonce",
    "defmethod",
    "defprotocol",
    "extend-type",
    "extend-protocol",
    "extend",
    "declare",
    "deftype",
    "defrecord",
];

/// The executable body of a top-level wrapper that can introduce Vars.
pub(super) fn definition_body(form: &SForm) -> &[SForm] {
    let Form::List(items) = form.node.strip_meta() else {
        return &[];
    };
    let first = if head_is(form, &["do"]) {
        1
    } else if head_is(
        form,
        &[
            "let", "let*", "letfn", "letfn*", "binding", "when", "when-not",
        ],
    ) {
        2
    } else {
        return &[];
    };
    items.get(first..).unwrap_or_default()
}

/// Whether evaluating this top-level form can register a build-time definition.
pub(super) fn has_definition(form: &SForm) -> bool {
    head_is(form, &DEFINITION_HEADS) || definition_body(form).iter().any(has_definition)
}

/// The public names a top-level `defprotocol` defines: the protocol and each
/// method, as the interpreter's `defprotocol` defines them (#1224). Empty for
/// any other form.
pub(super) fn protocol_vars(form: &SForm) -> Vec<(String, bool)> {
    if !head_is(form, &["defprotocol"]) {
        return Vec::new();
    }
    let Form::List(items) = form.node.strip_meta() else {
        return Vec::new();
    };
    let Some(Form::Symbol(protocol)) = items.get(1).map(|target| target.node.strip_meta()) else {
        return Vec::new();
    };
    let methods = items
        .iter()
        .skip(2)
        .filter_map(|method| match method.node.strip_meta() {
            Form::List(parts) => match parts.first().map(|head| head.node.strip_meta()) {
                Some(Form::Symbol(name)) if name.ns.is_none() => Some(name.name.clone()),
                _ => None,
            },
            _ => None,
        });
    std::iter::once(protocol.name.clone())
        .chain(methods)
        .map(|name| (name, false))
        .collect()
}

/// The simple name and privacy of a top-level `def`, `defn`, `defn-`,
/// `defmulti` or `defonce`.
///
/// `defn-` and a name marked `^:private` or `^{:private true}` are private.
/// `None` for any other form or a definition without a simple name.
pub(super) fn defined_var(form: &SForm) -> Option<(String, bool)> {
    if !head_is(form, &DEFINITION_HEADS[..5]) {
        return None;
    }
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let target = items.get(1)?;
    let Form::Symbol(name) = target.node.strip_meta() else {
        return None;
    };
    let private = head_is(form, &["defn-"]) || marked_private(target);
    name.ns.is_none().then(|| (name.name.clone(), private))
}

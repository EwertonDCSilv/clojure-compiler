//! Syntax of `defmacro` and of the top-level forms the expander recognizes.
//!
//! These helpers only inspect forms; evaluation lives in the parent module.

use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};

/// One `defmacro` arity: its parameter vector and body forms.
pub(super) type MacroMethod<'f> = (&'f SForm, &'f [SForm]);

/// A parsed `defmacro`: its simple name, visibility and arities.
pub(super) struct MacroDefinition<'f> {
    /// The macro's simple name.
    pub(super) name: String,
    /// Whether `^:private` or `{:private true}` marks the macro.
    pub(super) private: bool,
    /// Every arity in source order.
    pub(super) methods: Vec<MacroMethod<'f>>,
}

/// Splits `(defmacro name doc? attr-map? [params] body...)` or its multi-arity form.
///
/// # Errors
///
/// Returns E0133 at the offending form for a missing or qualified name and for a
/// body that is neither a parameter vector nor a list of arities.
pub(super) fn parse_defmacro(form: &SForm) -> Result<MacroDefinition<'_>, Diagnostic> {
    let malformed = |at: &SForm, detail: &str| {
        Diagnostic::error("E0133", format!("defmacro malformado: {detail}")).with_span(at.span)
    };
    let Form::List(items) = &form.node else {
        return Err(malformed(form, "esperava uma lista"));
    };
    let (name, mut private) = match items.get(1).map(|item| (item, item.node.strip_meta())) {
        Some((item, Form::Symbol(name))) if name.ns.is_none() => {
            (name.name.clone(), marked_private(item))
        }
        Some((item, _)) => return Err(malformed(item, "o nome deve ser um símbolo simples")),
        None => return Err(malformed(form, "falta o nome")),
    };
    let mut rest = &items[2..];
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Str(_)) {
        rest = &rest[1..];
    }
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Map(_)) {
        private |= declares_private(&rest[0]);
        rest = &rest[1..];
    }
    let methods = macro_methods(rest)
        .ok_or_else(|| malformed(form, "esperava [params] corpo ou aridades"))?;
    Ok(MacroDefinition {
        name,
        private,
        methods,
    })
}

/// Whether a name carries `^:private` or `^{:private true}` metadata.
fn marked_private(name: &SForm) -> bool {
    match &name.node {
        Form::Meta { meta, form } => declares_private(meta) || marked_private(form),
        _ => false,
    }
}

/// Whether a metadata form is `:private` or a map with `:private true`.
fn declares_private(meta: &SForm) -> bool {
    match meta.node.strip_meta() {
        Form::Keyword(key) => key.ns.is_none() && key.name == "private",
        Form::Map(pairs) => pairs.iter().any(|(key, value)| {
            matches!(&key.node, Form::Keyword(k) if k.ns.is_none() && k.name == "private")
                && matches!(value.node, Form::Bool(true))
        }),
        _ => false,
    }
}

/// Returns each arity of a single- or multi-arity macro body.
fn macro_methods(rest: &[SForm]) -> Option<Vec<MacroMethod<'_>>> {
    match rest.first()?.node.strip_meta() {
        Form::Vector(_) => Some(vec![(&rest[0], &rest[1..])]),
        Form::List(_) => rest
            .iter()
            .map(|method| match method.node.strip_meta() {
                Form::List(parts) if is_vector(parts.first()?) => Some((&parts[0], &parts[1..])),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// Builds `([&form &env params...] body...)` for one macro arity.
pub(super) fn macro_arity(params: &SForm, body: Vec<SForm>, at: &SForm) -> SForm {
    let mut vector = vec![symbol("&form", at), symbol("&env", at)];
    if let Form::Vector(declared) = params.node.strip_meta() {
        vector.extend(declared.iter().cloned());
    }
    let mut items = vec![Spanned::new(Form::Vector(vector), params.span)];
    items.extend(body);
    Spanned::new(Form::List(items), at.span)
}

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
/// multimethod (#1090), and protocols with their extensions (#1224).
pub(super) const DEFINITION_HEADS: [&str; 10] = [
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
];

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

/// Whether `form` is a vector.
fn is_vector(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Vector(_))
}

/// Unqualified symbol at the span of `at`.
pub(super) fn symbol(name: &str, at: &SForm) -> SForm {
    Spanned::new(Form::sym(name), at.span)
}

//! The `defmacro` grammar shared by the CLI's build-time expander and the
//! bootstrap interpreter (#1234, ADR-0029): the name, its privacy, the
//! optional docstring and attribute map, and every arity, plus the function
//! arity that receives `&form` and `&env` before the declared parameters.

use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};

/// One `defmacro` arity: its parameter vector and body forms.
pub type MacroMethod<'f> = (&'f SForm, &'f [SForm]);

/// A parsed `defmacro`: its simple name, visibility and arities.
pub struct MacroDefinition<'f> {
    /// The macro's simple name.
    pub name: String,
    /// Whether `^:private` or `{:private true}` marks the macro.
    pub private: bool,
    /// Every arity in source order.
    pub methods: Vec<MacroMethod<'f>>,
}

/// Splits `(defmacro name doc? attr-map? [params] body...)` or its multi-arity form.
///
/// # Errors
///
/// Returns E0133 at the offending form for a missing or qualified name and for a
/// body that is neither a parameter vector nor a list of arities.
pub fn parse_defmacro(form: &SForm) -> Result<MacroDefinition<'_>, Diagnostic> {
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
pub fn marked_private(name: &SForm) -> bool {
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
pub fn macro_arity(params: &SForm, body: Vec<SForm>, at: &SForm) -> SForm {
    let mut vector = vec![symbol("&form", at), symbol("&env", at)];
    if let Form::Vector(declared) = params.node.strip_meta() {
        vector.extend(declared.iter().cloned());
    }
    let mut items = vec![Spanned::new(Form::Vector(vector), params.span)];
    items.extend(body);
    Spanned::new(Form::List(items), at.span)
}

/// Whether `form` is a vector.
fn is_vector(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Vector(_))
}

/// Unqualified symbol at the span of `at`.
fn symbol(name: &str, at: &SForm) -> SForm {
    Spanned::new(Form::sym(name), at.span)
}

#[cfg(test)]
#[path = "../tests/unit/defmacro/mod.rs"]
mod tests;

//! Build-time expansion of same-namespace user macros (ADR-0004, issue #212).
//!
//! This stage runs after dependency loading and before semantic analysis.
//! Top-level forms are grouped by source file and, within a file, by its `ns`
//! declarations; a file starts in `user`, matching the reader's default context. A namespace without
//! `defmacro` passes through untouched, so programs without user macros reach
//! the analyzer unchanged. A namespace that defines macros gets its own
//! bootstrap [`Interp`]: each `defmacro` becomes an interpreted function taking
//! `&form`, `&env` (always `nil`) and the declared parameters, and the
//! namespace's `def`/`defn`/`defn-` forms are evaluated in source order so macro
//! bodies can call earlier helpers. `defmacro` forms are removed from the
//! compiled program.
//!
//! Later forms are expanded to a fixed point: a list whose head names a macro of
//! the namespace, unqualified or qualified with it (as syntax quote emits), is
//! replaced by the macro result, converted back to syntax with the call's span.
//! `quote` forms are never traversed. Expansion does not track lexical locals,
//! so a local that shadows a macro name in operator position is still expanded.
//!
//! The interpreter has no file, network, environment or process primitives, so
//! expansion cannot perform I/O. Helpers the interpreter cannot evaluate are
//! skipped; a macro that needs them fails with E0130 naming them. Cross-namespace
//! macros are **Planned** (issue #213).

use clojure_diagnostics::Diagnostic;
use clojure_interp::{form_to_value, value_to_form, Interp};
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::Value;
use std::collections::HashMap;

/// Maximum chain of nested expansions of one call before E0131.
const MAX_EXPANSION_DEPTH: usize = 256;

/// Expands user macros in `forms`, preserving the order of every other form.
///
/// # Errors
///
/// Returns E0133 for a malformed `defmacro`, E0130 when a macro definition or
/// call fails in the interpreter, E0131 when expansion does not terminate within
/// [`MAX_EXPANSION_DEPTH`], and E0132 when a macro returns a function.
pub(crate) fn expand_user_macros(forms: Vec<SForm>) -> Result<Vec<SForm>, Diagnostic> {
    let mut output = Vec::with_capacity(forms.len());
    let mut group = Vec::new();
    let mut namespace = String::from("user");
    let mut source = forms.first().map(|form| form.span.source);
    for form in forms {
        let new_file = Some(form.span.source) != source;
        let declared = declared_namespace(&form);
        if new_file || declared.is_some() {
            output.extend(expand_namespace(&namespace, std::mem::take(&mut group))?);
            namespace = declared.unwrap_or_else(|| String::from("user"));
            source = Some(form.span.source);
        }
        group.push(form);
    }
    output.extend(expand_namespace(&namespace, group)?);
    Ok(output)
}

/// Expands the top-level forms of one namespace in source order.
fn expand_namespace(namespace: &str, forms: Vec<SForm>) -> Result<Vec<SForm>, Diagnostic> {
    if !forms.iter().any(|form| head_is(form, &["defmacro"])) {
        return Ok(forms);
    }
    let mut macros = NamespaceMacros::new(namespace)?;
    let mut output = Vec::with_capacity(forms.len());
    for form in forms {
        if head_is(&form, &["defmacro"]) {
            macros.define(&form)?;
            continue;
        }
        let form = macros.expand(form, 0)?;
        macros.remember(&form);
        output.push(form);
    }
    Ok(output)
}

/// The macros, helpers and interpreter of one namespace.
struct NamespaceMacros {
    namespace: String,
    interp: Interp,
    macros: HashMap<String, Value>,
    /// Definitions the interpreter could not evaluate, reported on failures.
    skipped: Vec<String>,
}

impl NamespaceMacros {
    fn new(namespace: &str) -> Result<Self, Diagnostic> {
        let interp = Interp::with_core().map_err(|message| {
            Diagnostic::error(
                "E0130",
                format!("interpretador de macros indisponível: {message}"),
            )
        })?;
        Ok(Self {
            namespace: namespace.to_owned(),
            interp,
            macros: HashMap::new(),
            skipped: Vec::new(),
        })
    }

    /// Evaluates one `defmacro` and registers it under its simple name.
    fn define(&mut self, form: &SForm) -> Result<(), Diagnostic> {
        let (name, methods) = parse_defmacro(form)?;
        let mut arities = vec![symbol("fn", form)];
        for (params, body) in methods {
            let mut expanded = Vec::with_capacity(body.len());
            for item in body {
                expanded.push(self.expand(item.clone(), 0)?);
            }
            arities.push(macro_arity(params, expanded, form));
        }
        let function = self
            .interp
            .eval_top(&Spanned::new(Form::List(arities), form.span))
            .map_err(|error| self.failure(form, &name, &error.msg))?;
        self.macros.insert(name, function);
        Ok(())
    }

    /// Replaces macro calls in `form` until no call of this namespace remains.
    fn expand(&mut self, form: SForm, depth: usize) -> Result<SForm, Diagnostic> {
        let span = form.span;
        let node = match form.node {
            Form::List(items) => {
                if let Some((name, function)) = self.macro_call(&items) {
                    let call = Spanned::new(Form::List(items), span);
                    let expanded = self.call(&name, &function, &call, depth)?;
                    return self.expand(expanded, depth + 1);
                }
                if head_is_quote(&items) {
                    Form::List(items)
                } else {
                    Form::List(self.expand_all(items, depth)?)
                }
            }
            Form::Vector(items) => Form::Vector(self.expand_all(items, depth)?),
            Form::Set(items) => Form::Set(self.expand_all(items, depth)?),
            Form::Map(pairs) => Form::Map(self.expand_pairs(pairs, depth)?),
            Form::Meta { meta, form } => Form::Meta {
                meta,
                form: Box::new(self.expand(*form, depth)?),
            },
            other => other,
        };
        Ok(Spanned::new(node, span))
    }

    fn expand_all(&mut self, items: Vec<SForm>, depth: usize) -> Result<Vec<SForm>, Diagnostic> {
        items
            .into_iter()
            .map(|item| self.expand(item, depth))
            .collect()
    }

    fn expand_pairs(
        &mut self,
        pairs: Vec<(SForm, SForm)>,
        depth: usize,
    ) -> Result<Vec<(SForm, SForm)>, Diagnostic> {
        pairs
            .into_iter()
            .map(|(key, value)| Ok((self.expand(key, depth)?, self.expand(value, depth)?)))
            .collect()
    }

    /// The macro named by a list head, unqualified or qualified with this namespace.
    fn macro_call(&self, items: &[SForm]) -> Option<(String, Value)> {
        let Form::Symbol(name) = items.first()?.node.strip_meta() else {
            return None;
        };
        if name.ns.as_deref().is_some_and(|ns| ns != self.namespace) {
            return None;
        }
        let function = self.macros.get(&name.name)?;
        Some((name.name.clone(), function.clone()))
    }

    /// Invokes a macro with `&form`, `&env` and its unevaluated arguments.
    fn call(
        &mut self,
        name: &str,
        function: &Value,
        call: &SForm,
        depth: usize,
    ) -> Result<SForm, Diagnostic> {
        if depth >= MAX_EXPANSION_DEPTH {
            return Err(Diagnostic::error(
                "E0131",
                format!("expansão da macro {name} excedeu {MAX_EXPANSION_DEPTH} níveis"),
            )
            .with_span(call.span));
        }
        let Form::List(items) = &call.node else {
            return Err(self.failure(call, name, "chamada de macro malformada"));
        };
        let mut args = vec![form_to_value(call), Value::Nil];
        args.extend(items[1..].iter().map(form_to_value));
        let value = self
            .interp
            .invoke_pub(function, args)
            .map_err(|error| self.failure(call, name, &error.msg))?;
        value_to_form(&value, call.span).map_err(|message| {
            Diagnostic::error(
                "E0132",
                format!("macro {name} não produziu uma forma: {message}"),
            )
            .with_span(call.span)
        })
    }

    /// Evaluates a top-level definition so later macro bodies can call it.
    fn remember(&mut self, form: &SForm) {
        if !head_is(form, &["def", "defn", "defn-"]) {
            return;
        }
        if self.interp.eval_top(form).is_err() {
            self.skipped.push(definition_name(form));
        }
    }

    /// Builds an E0130 diagnostic, naming helpers the interpreter skipped.
    fn failure(&self, at: &SForm, name: &str, message: &str) -> Diagnostic {
        let diagnostic =
            Diagnostic::error("E0130", format!("erro ao expandir macro {name}: {message}"))
                .with_span(at.span);
        if self.skipped.is_empty() {
            return diagnostic;
        }
        diagnostic.with_note(format!(
            "definições não avaliadas em build-time: {}",
            self.skipped.join(", ")
        ))
    }
}

/// One `defmacro` arity: its parameter vector and body forms.
type MacroMethod<'f> = (&'f SForm, &'f [SForm]);

/// Splits `(defmacro name doc? attr-map? [params] body...)` or its multi-arity form.
fn parse_defmacro(form: &SForm) -> Result<(String, Vec<MacroMethod<'_>>), Diagnostic> {
    let malformed = |at: &SForm, detail: &str| {
        Diagnostic::error("E0133", format!("defmacro malformado: {detail}")).with_span(at.span)
    };
    let Form::List(items) = &form.node else {
        return Err(malformed(form, "esperava uma lista"));
    };
    let name = match items.get(1).map(|item| (item, item.node.strip_meta())) {
        Some((_, Form::Symbol(name))) if name.ns.is_none() => name.name.clone(),
        Some((item, _)) => return Err(malformed(item, "o nome deve ser um símbolo simples")),
        None => return Err(malformed(form, "falta o nome")),
    };
    let mut rest = &items[2..];
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Str(_)) {
        rest = &rest[1..];
    }
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Map(_)) {
        rest = &rest[1..];
    }
    macro_methods(rest)
        .ok_or_else(|| malformed(form, "esperava [params] corpo ou aridades"))
        .map(|methods| (name, methods))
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
fn macro_arity(params: &SForm, body: Vec<SForm>, at: &SForm) -> SForm {
    let mut vector = vec![symbol("&form", at), symbol("&env", at)];
    if let Form::Vector(declared) = params.node.strip_meta() {
        vector.extend(declared.iter().cloned());
    }
    let mut items = vec![Spanned::new(Form::Vector(vector), params.span)];
    items.extend(body);
    Spanned::new(Form::List(items), at.span)
}

/// The namespace named by a top-level `(ns name ...)` form.
fn declared_namespace(form: &SForm) -> Option<String> {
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
fn head_is(form: &SForm, names: &[&str]) -> bool {
    let Form::List(items) = form.node.strip_meta() else {
        return false;
    };
    matches!(
        items.first().map(|head| head.node.strip_meta()),
        Some(Form::Symbol(Name { ns, name }))
            if (ns.is_none() || ns.as_deref() == Some("clojure.core")) && names.contains(&name.as_str())
    )
}

fn head_is_quote(items: &[SForm]) -> bool {
    matches!(
        items.first().map(|head| head.node.strip_meta()),
        Some(Form::Symbol(Name { ns: None, name })) if name == "quote"
    )
}

/// The defined name of a `def`/`defn` form, for diagnostics.
fn definition_name(form: &SForm) -> String {
    match &form.node {
        Form::List(items) => items
            .get(1)
            .map(|name| name.node.to_string())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn is_vector(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Vector(_))
}

fn symbol(name: &str, at: &SForm) -> SForm {
    Spanned::new(Form::sym(name), at.span)
}

#[cfg(test)]
#[path = "../tests/unit/macroexpand/mod.rs"]
mod tests;

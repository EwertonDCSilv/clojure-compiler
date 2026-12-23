//! Calls registered data readers in bootstrap interpreters of their namespaces
//! (#753).

use super::Registry;
use clojure_diagnostics::Diagnostic;
use clojure_interp::{form_to_value, value_to_form, GensymCounter, Interp};
use clojure_reader::DataReaders;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::Value;
use std::collections::BTreeMap;

/// Data readers that call the registered Var of a tag with the literal's value
/// and read the returned value back as the replacing form; a nil result is
/// E0047, as Clojure's source reader rejects it.
pub(super) struct Runner<'r> {
    registry: &'r Registry,
    gensym: &'r GensymCounter,
    /// Top-level forms of each namespace loaded before the file being read.
    loaded: BTreeMap<String, Vec<SForm>>,
    /// Interpreters already built, by namespace.
    interpreters: BTreeMap<String, Interp>,
}

impl<'r> Runner<'r> {
    /// A runner for `registry` whose interpreters draw generated names from
    /// the build's shared `gensym` counter.
    pub(super) fn new(registry: &'r Registry, gensym: &'r GensymCounter) -> Self {
        Self {
            registry,
            gensym,
            loaded: BTreeMap::new(),
            interpreters: BTreeMap::new(),
        }
    }

    /// Makes the namespaces of `forms`, the program read so far, the ones a
    /// data reader may come from.
    pub(super) fn set_loaded(&mut self, forms: &[SForm]) {
        self.loaded = namespace_forms(forms);
    }

    /// Calls `var` on `value` and returns the result as a form spanning `span`.
    fn call(&mut self, var: &Name, value: &SForm, span: Span) -> Result<SForm, Diagnostic> {
        let interpreter = self.interpreter(var, span)?;
        let simple = Spanned::new(Form::Symbol(Name::simple(&var.name)), span);
        let function = interpreter
            .eval_top(&simple)
            .map_err(|_| unbound(var, span))?;
        let result = interpreter
            .invoke_pub(&function, vec![form_to_value(value)])
            .map_err(|error| reader_error(var, &error.msg, span))?;
        if matches!(result, Value::Nil) {
            // LispReader takes a nil data reader result for "no form" and fails
            // with "No dispatch macro"; clojure.edn instead keeps nil.
            return Err(reader_error(var, "retornou nil, que não é uma forma", span));
        }
        value_to_form(&result, span).map_err(|message| reader_error(var, &message, span))
    }

    /// The interpreter of `var`'s namespace, built on first use from its
    /// definitions.
    fn interpreter(&mut self, var: &Name, span: Span) -> Result<&mut Interp, Diagnostic> {
        // INVARIANT: the registry only holds namespace-qualified Vars.
        let namespace = var.ns.clone().unwrap_or_default();
        if !self.interpreters.contains_key(&namespace) {
            let forms = self
                .loaded
                .get(&namespace)
                .ok_or_else(|| unbound(var, span))?;
            let interpreter = build_interpreter(&namespace, forms, self.gensym)
                .map_err(|message| reader_error(var, &message, span))?;
            self.interpreters.insert(namespace.clone(), interpreter);
        }
        Ok(self
            .interpreters
            .get_mut(&namespace)
            .expect("interpreter inserted above"))
    }
}

impl DataReaders for Runner<'_> {
    fn read_tag(
        &mut self,
        tag: &Name,
        value: SForm,
        span: Span,
    ) -> Option<Result<SForm, Diagnostic>> {
        let var = self.registry.var_of(tag)?.clone();
        Some(self.call(&var, &value, span))
    }
}

/// An interpreter of `namespace` that has evaluated its `ns` form and its
/// `def`, `defn` and `defn-` forms in order; a definition the interpreter
/// rejects is skipped, as build-time macro helpers are.
fn build_interpreter(
    namespace: &str,
    forms: &[SForm],
    gensym: &GensymCounter,
) -> Result<Interp, String> {
    let mut interpreter =
        crate::command_thread::budgeted(Interp::with_core_and_gensym(gensym.clone())?);
    interpreter.set_namespace(namespace);
    for form in forms.iter().filter(|form| is_definition(form)) {
        let _ = interpreter.eval_top(form);
    }
    Ok(interpreter)
}

/// Whether `form` is an `ns`, `def`, `defn` or `defn-` form.
fn is_definition(form: &SForm) -> bool {
    let Form::List(items) = &form.node else {
        return false;
    };
    matches!(
        items.first().map(|head| &head.node),
        Some(Form::Symbol(name)) if name.ns.is_none()
            && matches!(name.name.as_str(), "ns" | "def" | "defn" | "defn-")
    )
}

/// The top-level forms of `forms` grouped by namespace: a source starts in
/// `user`, and an `ns` form switches to the namespace it names, as the
/// build-time macro expander groups them.
pub(super) fn namespace_forms(forms: &[SForm]) -> BTreeMap<String, Vec<SForm>> {
    let mut groups: BTreeMap<String, Vec<SForm>> = BTreeMap::new();
    let mut namespace = String::from("user");
    let mut source = None;
    for form in forms {
        if source != Some(form.span.source) {
            namespace = String::from("user");
            source = Some(form.span.source);
        }
        if let Some(declared) = declared_namespace(form) {
            namespace = declared;
        }
        groups
            .entry(namespace.clone())
            .or_default()
            .push(form.clone());
    }
    groups
}

/// The namespace an `(ns name ...)` form declares.
fn declared_namespace(form: &SForm) -> Option<String> {
    let Form::List(items) = &form.node else {
        return None;
    };
    match (
        items.first().map(|head| &head.node),
        items.get(1).map(|name| name.node.strip_meta()),
    ) {
        (Some(Form::Symbol(head)), Some(Form::Symbol(name)))
            if head.ns.is_none() && head.name == "ns" =>
        {
            Some(name.to_string())
        }
        _ => None,
    }
}

/// E0047 for a data reader Var that is not loaded or not defined, as the JVM
/// calls an unbound Var.
fn unbound(var: &Name, span: Span) -> Diagnostic {
    Diagnostic::error(
        "E0047",
        format!("data reader #'{var} não está definido: o namespace {} precisa ser carregado (require) antes do uso da tag", var.ns.as_deref().unwrap_or("")),
    )
    .with_span(span)
}

/// E0047 for data reader `var` failing with `message`.
fn reader_error(var: &Name, message: &str, span: Span) -> Diagnostic {
    Diagnostic::error("E0047", format!("erro no data reader #'{var}: {message}")).with_span(span)
}

#[cfg(test)]
#[path = "../../tests/unit/data_readers/runner/mod.rs"]
mod tests;

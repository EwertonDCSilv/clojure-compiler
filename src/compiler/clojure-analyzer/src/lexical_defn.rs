//! Lower direct definitions in top-level let bodies before namespace registration.
//!
//! Each generated global owns its closure. Installation stays in the original
//! let body, where fn captures share the let bindings and evaluation order.

use crate::core_names::{names_form, CORE_NS};
use crate::top_level::parse_methods;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Emits global slots for each top-level let and installs closures in body order.
pub(crate) fn lower(forms: Vec<SForm>) -> Vec<SForm> {
    let mut lowered = Vec::with_capacity(forms.len());
    for form in forms {
        if let Some(body) = lower_let(&form, &mut lowered) {
            lowered.push(body);
        } else {
            lowered.push(form);
        }
    }
    lowered
}

/// Transforms the direct body of a top-level let only when it contains a definition.
fn lower_let(form: &SForm, slots: &mut Vec<SForm>) -> Option<SForm> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, bindings, body @ ..] = items.as_slice() else {
        return None;
    };
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    if !(names_form(name, "let") || names_form(name, "let*")) {
        return None;
    }
    if !matches!(bindings.node.strip_meta(), Form::Vector(_)) {
        return None;
    }

    let before = slots.len();
    let mut parts = vec![head.clone(), bindings.clone()];
    parts.extend(
        body.iter()
            .map(|item| install_closure(item, slots).unwrap_or_else(|| item.clone())),
    );
    (slots.len() != before).then(|| Spanned::new(Form::List(parts), form.span))
}

/// Allocates a namespace slot and replaces the definition with its runtime store.
fn install_closure(form: &SForm, slots: &mut Vec<SForm>) -> Option<SForm> {
    let (binding, _, methods) = defn_parts(form)?;
    parse_methods(methods)?;
    let span = form.span;
    slots.push(list(
        [
            core("def", span),
            binding.clone(),
            Spanned::new(Form::Nil, span),
        ],
        span,
    ));
    let closure = list(
        std::iter::once(core("fn", span)).chain(methods.iter().cloned()),
        span,
    );
    Some(list(
        [core("__cljn-set-global!", span), binding.clone(), closure],
        span,
    ))
}

/// Builds a core-qualified symbol for a compiler-generated form.
fn core(name: &str, span: Span) -> SForm {
    let name = Name::qualified(CORE_NS, name);
    Spanned::new(Form::Symbol(name), span)
}

/// Builds a synthetic list whose diagnostics point at the original definition.
fn list(parts: impl IntoIterator<Item = SForm>, span: Span) -> SForm {
    Spanned::new(Form::List(parts.into_iter().collect()), span)
}

/// Locates the name and method forms shared by static and lexically captured defn.
pub(super) fn defn_parts(f: &SForm) -> Option<(&SForm, &Name, &[SForm])> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let [head, name_form, methods @ ..] = items.as_slice() else {
        return None;
    };
    let Form::Symbol(head) = head.node.strip_meta() else {
        return None;
    };
    if !(names_form(head, "defn") || names_form(head, "defn-")) {
        return None;
    }
    let Form::Symbol(name) = name_form.node.strip_meta() else {
        return None;
    };
    if name.ns.is_some() {
        return None;
    }
    Some((name_form, name, defn_methods(methods)))
}

/// Skips optional documentation and attribute maps while retaining method bodies.
fn defn_methods(mut methods: &[SForm]) -> &[SForm] {
    if methods.len() > 1 && matches!(methods[0].node.strip_meta(), Form::Str(_)) {
        methods = &methods[1..];
    }
    if methods.len() > 1 && matches!(methods[0].node.strip_meta(), Form::Map(_)) {
        methods = &methods[1..];
    }
    let multi = matches!(
        methods.first().map(|form| form.node.strip_meta()),
        Some(Form::List(_))
    );
    if multi
        && matches!(
            methods.last().map(|form| form.node.strip_meta()),
            Some(Form::Map(_))
        )
    {
        return &methods[..methods.len() - 1];
    }
    methods
}

#[cfg(test)]
#[path = "../tests/unit/lexical_defn/mod.rs"]
mod tests;

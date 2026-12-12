//! Static top-level initialization for `defonce`, normalized before analysis.
//!
//! Each namespace keeps its source-order history of initialized names. The
//! first `defonce` becomes an ordinary rooted global, and a later `defonce` for
//! an initialized name contributes no runtime work.

use crate::core_names::builtin_name;
use crate::top_level::{form_ns, mangle};
use clojure_diagnostics::{Diagnostic, Diagnostics};
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashSet;

/// Rewrites top-level `defonce` definitions and reports malformed forms.
pub(crate) fn normalize(forms: &mut Vec<SForm>, diags: &mut Diagnostics) {
    if !forms
        .iter()
        .any(|form| definition(form).is_some_and(|(head, _)| head == "defonce"))
    {
        return;
    }
    let mut namespace = String::from("user");
    let mut initialized = HashSet::new();
    forms.retain_mut(|form| {
        if let Some(name) = form_ns(form) {
            namespace = name;
            return true;
        }
        normalize_form(form, &namespace, &mut initialized, diags)
    });
}

/// Classifies supported top-level forms by their core operator.
fn definition(form: &SForm) -> Option<(&str, &[SForm])> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let Form::Symbol(head) = items.first()?.node.strip_meta() else {
        return None;
    };
    Some((builtin_name(head)?, items))
}

/// Keeps ordinary forms, records initialized names, and lowers a first defonce.
fn normalize_form(
    form: &mut SForm,
    namespace: &str,
    initialized: &mut HashSet<String>,
    diags: &mut Diagnostics,
) -> bool {
    let Some((head, items)) = definition(form) else {
        return true;
    };
    if !matches!(head, "def" | "defn" | "defn-" | "defonce") {
        return true;
    }
    let name = items.get(1).and_then(|item| match item.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() => Some(&name.name),
        _ => None,
    });
    if head != "defonce" {
        if let Some(name) = name.filter(|_| items.len() >= 3) {
            initialized.insert(mangle(namespace, name));
        }
        return true;
    }
    let Some(name) = name.filter(|_| items.len() == 3) else {
        diags.push(
            Diagnostic::error("E0100", "defonce requer nome simples e um inicializador")
                .with_span(form.span),
        );
        return false;
    };
    if !initialized.insert(mangle(namespace, name)) {
        return false;
    }
    let mut lowered = items.to_vec();
    lowered[0].node = Form::Symbol(Name::simple("def"));
    form.node = Form::List(lowered);
    true
}

#[cfg(test)]
#[path = "../tests/unit/defonce/mod.rs"]
mod tests;

//! Lower inline Object methods to the same nominal capabilities as reify.

use crate::core_interfaces;
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};
use std::borrow::Cow;

/// Normalizes methods belonging to an Object section and keeps other
/// sections intact. Returns None for an unsupported Object method.
pub(super) fn normalize(specs: Cow<'_, [SForm]>) -> Option<Cow<'_, [SForm]>> {
    if !specs.iter().any(is_object_section) {
        return Some(specs);
    }
    let mut object = false;
    let mut items = specs.into_owned();
    for item in &mut items {
        if matches!(item.node.strip_meta(), Form::Symbol(_)) {
            object = is_object_section(item);
        } else if object {
            *item = method(item)?;
        }
    }
    Some(Cow::Owned(items))
}

/// Whether this form starts a Java Object section.
fn is_object_section(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Symbol(name)
        if name.ns.is_none() && matches!(name.name.as_str(), "Object" | "java.lang.Object"))
}

/// Names the nominal slot for a fixed-arity Object method.
fn method(form: &SForm) -> Option<SForm> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, parameters, body @ ..] = items.as_slice() else {
        return None;
    };
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    let Form::Vector(params) = parameters.node.strip_meta() else {
        return None;
    };
    let capability = core_interfaces::capability("Object", &name.name, params.len())?;
    let mut method = vec![
        Spanned::new(Form::sym(capability), head.span),
        parameters.clone(),
    ];
    method.extend_from_slice(body);
    Some(Spanned::new(Form::List(method), form.span))
}

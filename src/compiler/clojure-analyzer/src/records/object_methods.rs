//! Normalize inline java.lang.Object methods before record protocol lowering.
//! Only toString has a nominal runtime slot in this subset.

use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};

/// Internal registration name for the runtime's nominal Object.toString slot.
pub(crate) const TO_STRING_METHOD: &str = "__cljn-record-to-string";

/// Identifies the Java Object section in a record declaration.
pub(super) fn is_object_section(name: &Name) -> bool {
    name.ns.is_none() && matches!(name.name.as_str(), "Object" | "java.lang.Object")
}

/// Renames a unary toString override and validates its returned string or nil.
pub(super) fn normalize(method: &[SForm]) -> Option<Vec<SForm>> {
    let [head, params, body @ ..] = method else {
        return None;
    };
    if !matches!(head.node.strip_meta(), Form::Symbol(name)
        if name.ns.is_none() && name.name == "toString")
    {
        return Some(method.to_vec());
    }
    let Form::Vector(receivers) = params.node.strip_meta() else {
        return None;
    };
    if !matches!(receivers.as_slice(), [receiver]
        if matches!(receiver.node.strip_meta(), Form::Symbol(name)
            if name.ns.is_none() && name.name != "&"))
    {
        return None;
    }
    let span = head.span;
    let atom = |node| Spanned::new(node, span);
    let mut body_form = vec![atom(Form::sym("do"))];
    body_form.extend_from_slice(body);
    let checked = atom(Form::List(vec![
        atom(Form::Symbol(Name::qualified(
            "clojure.core",
            "__cljn-check-record-string",
        ))),
        atom(Form::List(body_form)),
    ]));
    Some(vec![
        atom(Form::sym(TO_STRING_METHOD)),
        params.clone(),
        checked,
    ])
}

#[cfg(test)]
#[path = "../../tests/unit/record_object_methods/mod.rs"]
mod tests;

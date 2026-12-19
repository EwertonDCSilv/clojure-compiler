//! Normalize java.io.Closeable methods before ordinary deftype protocol lowering.
//! The internal protocol in compiled core provides dispatch and the instance query.

use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};
use std::borrow::Cow;

const CLOSEABLE: &str = "java.io.Closeable";
const CLOSE_METHOD: &str = "__cljn-deftype-close";

/// Whether the namespace imports the short name for java.io.Closeable.
pub(super) fn imported(namespace: &SForm) -> bool {
    crate::refers::form_refers(namespace)
        .imports
        .get("Closeable")
        .is_some_and(|class| class == CLOSEABLE)
}

/// Substitutes the compiled core method only in the java.io.Closeable section.
pub(super) fn normalize(specs: &[SForm], short_name: bool) -> Option<Cow<'_, [SForm]>> {
    let Some(index) = specs.iter().position(|spec| is_interface(spec, short_name)) else {
        return Some(Cow::Borrowed(specs));
    };
    let [method, remaining @ ..] = &specs[index + 1..] else {
        return None;
    };
    if remaining
        .first()
        .is_some_and(|spec| !matches!(spec.node.strip_meta(), Form::Symbol(_)))
        || remaining.iter().any(|spec| is_interface(spec, short_name))
    {
        return None;
    }
    let close = renamed_method(method)?;
    let mut result = specs.to_vec();
    result[index + 1] = close;
    Some(Cow::Owned(result))
}

/// Recognizes the qualified interface and its namespace-local imported name.
fn is_interface(spec: &SForm, short_name: bool) -> bool {
    matches!(spec.node.strip_meta(), Form::Symbol(name)
        if name.ns.is_none() && (name.name == CLOSEABLE || short_name && name.name == "Closeable"))
}

/// Validates the receiver-only close method before assigning its internal name.
fn renamed_method(method: &SForm) -> Option<SForm> {
    let Form::List(items) = method.node.strip_meta() else {
        return None;
    };
    let [head, params, body @ ..] = items.as_slice() else {
        return None;
    };
    let named_close = matches!(head.node.strip_meta(), Form::Symbol(name)
        if name.ns.is_none() && name.name == "close");
    let unary = matches!(params.node.strip_meta(), Form::Vector(items)
        if matches!(items.as_slice(), [receiver]
            if matches!(receiver.node.strip_meta(), Form::Symbol(name)
                if name.ns.is_none() && name.name != "&")));
    (named_close && unary).then_some(())?;
    let name = Spanned::new(Form::Symbol(Name::simple(CLOSE_METHOD)), head.span);
    let mut forms = vec![name, params.clone()];
    forms.extend_from_slice(body);
    Some(Spanned::new(Form::List(forms), method.span))
}

#[cfg(test)]
#[path = "../../tests/unit/deftype_closeable/mod.rs"]
mod tests;

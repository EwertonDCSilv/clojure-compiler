//! Field projections for explicitly type-hinted compiled deftype receivers.
//!
//! Only immutable public fields are projected. The generated call checks the
//! nominal receiver class before indexing its boxed fields.

use super::TypeDecl;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// The public field indices of a particular deftype class.
pub(super) struct FieldLayout {
    class: String,
    indices: HashMap<String, i64>,
}

impl FieldLayout {
    /// Records each immutable field's index in the constructor field vector.
    pub(super) fn new(decl: &TypeDecl<'_>) -> Self {
        let indices = decl
            .fields
            .iter()
            .enumerate()
            .filter_map(|(index, field)| readable_field(field).map(|name| (name, index as i64)))
            .collect();
        Self {
            class: decl.class.clone(),
            indices,
        }
    }

    /// Produces the runtime projection for an exact field name and receiver.
    pub(super) fn project(
        &self,
        field: &str,
        receiver: impl FnOnce() -> SForm,
        span: Span,
    ) -> Option<Vec<SForm>> {
        let index = self.indices.get(field)?;
        let form = |node| Spanned::new(node, span);
        let name = Name::qualified("clojure.core", "__cljn-deftype-field");
        let class = form(Form::List(vec![
            form(Form::sym("quote")),
            form(Form::sym(&self.class)),
        ]));
        Some(vec![
            form(Form::Symbol(name)),
            receiver(),
            class,
            form(Form::Int(*index)),
        ])
    }
}

/// Returns the public symbol name of an immutable deftype field.
fn readable_field(field: &SForm) -> Option<String> {
    let policy = crate::mutable_fields::declaration(field)?;
    if policy.mutable {
        return None;
    }
    match field.node.strip_meta() {
        Form::Symbol(name) => Some(name.name.clone()),
        _ => None,
    }
}

/// The parts of a direct .field or .-field access on a known class hint.
pub(super) struct Projection<'a> {
    /// The field named by the operator.
    pub(super) field: &'a str,
    /// The receiver's explicit class name.
    pub(super) tag: &'a str,
    /// The receiver expression, preserved for a single evaluation.
    pub(super) receiver: &'a SForm,
    /// The span of the field operator.
    pub(super) span: Span,
}

/// Recognizes field shorthand with a class hint on the receiver itself.
pub(super) fn projection(items: &[SForm]) -> Option<Projection<'_>> {
    let [head, receiver] = items else {
        return None;
    };
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    if name.ns.is_some() {
        return None;
    }
    let field = name
        .name
        .strip_prefix(".-")
        .or_else(|| name.name.strip_prefix('.'))?;
    Some(Projection {
        field,
        tag: receiver_tag(receiver)?,
        receiver,
        span: head.span,
    })
}

/// Returns a symbol-valued :tag from reader-normalized metadata.
fn receiver_tag(receiver: &SForm) -> Option<&str> {
    let Form::Meta { meta, .. } = &receiver.node else {
        return None;
    };
    let Form::Map(entries) = &meta.node else {
        return None;
    };
    entries.iter().find_map(|(key, value)| {
        if let (Form::Keyword(key), Form::Symbol(tag)) = (&key.node, &value.node) {
            if key.ns.is_none() && key.name == "tag" && tag.ns.is_none() {
                return Some(tag.name.as_str());
            }
        }
        None
    })
}

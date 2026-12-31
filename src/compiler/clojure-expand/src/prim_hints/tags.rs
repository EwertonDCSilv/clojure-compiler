//! Reading and removing the primitive `:tag` of forms (#1530).
//!
//! The reader merges chained metadata into one map, outer keys winning, but a
//! macro may still build nested `^meta` layers; every function here reads the
//! outer layer first. A tag is primitive when it is the unqualified symbol
//! `long` or `double`, the only primitives a Clojure 1.12.5 fn accepts.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};

/// A primitive type that a tag coerces a value to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Prim {
    /// `long`.
    Long,
    /// `double`.
    Double,
}

/// The `:tag` a form's metadata carries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Tag {
    /// No `:tag`.
    Absent,
    /// The primitive tag `long` or `double`.
    Primitive(Prim),
    /// Any other tag, such as a class name.
    Other,
}

/// The `:tag` of the metadata of `form`, outer metadata first, as the
/// reader merges it with outer keys winning.
pub(super) fn tag_of(form: &SForm) -> Tag {
    let Form::Meta { meta, form } = &form.node else {
        return Tag::Absent;
    };
    let tag = match &meta.node {
        Form::Map(pairs) => map_tag(pairs),
        Form::Symbol(_) => tag_value(meta),
        _ => Tag::Absent,
    };
    match tag {
        Tag::Absent => tag_of(form),
        tag => tag,
    }
}

/// The `:tag` entry of the metadata or attribute map `pairs`.
pub(super) fn map_tag(pairs: &[(SForm, SForm)]) -> Tag {
    pairs
        .iter()
        .find(|(key, _)| is_tag_key(key))
        .map_or(Tag::Absent, |(_, value)| tag_value(value))
}

/// The tag that the value `value` of a `:tag` names.
fn tag_value(value: &SForm) -> Tag {
    match &value.node {
        Form::Symbol(name) if name.ns.is_none() && name.name == "long" => {
            Tag::Primitive(Prim::Long)
        }
        Form::Symbol(name) if name.ns.is_none() && name.name == "double" => {
            Tag::Primitive(Prim::Double)
        }
        _ => Tag::Other,
    }
}

/// Whether `key` is the keyword `:tag`.
fn is_tag_key(key: &SForm) -> bool {
    matches!(&key.node, Form::Keyword(name) if name.ns.is_none() && name.name == "tag")
}

/// `form` without a primitive `:tag` in its metadata or, for an attribute
/// map, among its entries; other metadata and tags are kept.
pub(super) fn without_primitive_tag(form: &SForm) -> SForm {
    match &form.node {
        Form::Map(pairs) => Spanned::new(Form::Map(without_primitive_entry(pairs)), form.span),
        Form::Meta { meta, form: inner } => {
            let inner = without_primitive_tag(inner);
            let meta = match &meta.node {
                Form::Map(pairs) => without_primitive_entry(pairs),
                Form::Symbol(_) if matches!(tag_value(meta), Tag::Primitive(_)) => Vec::new(),
                _ => return rewrap_with(meta, inner, form.span),
            };
            if meta.is_empty() {
                return inner;
            }
            let meta = Spanned::new(Form::Map(meta), form.span);
            rewrap_with(&meta, inner, form.span)
        }
        _ => form.clone(),
    }
}

/// `pairs` without a `:tag` entry that names a primitive.
fn without_primitive_entry(pairs: &[(SForm, SForm)]) -> Vec<(SForm, SForm)> {
    pairs
        .iter()
        .filter(|(key, value)| !(is_tag_key(key) && matches!(tag_value(value), Tag::Primitive(_))))
        .cloned()
        .collect()
}

/// `replacement` under the primitive-free metadata of `original`.
pub(super) fn rewrap(original: &SForm, replacement: SForm) -> SForm {
    let Form::Meta { .. } = &original.node else {
        return replacement;
    };
    let stripped = without_primitive_tag(original);
    replace_target(&stripped, replacement)
}

/// The metadata layers of `form` around `target` in place of the form they
/// carry.
fn replace_target(form: &SForm, target: SForm) -> SForm {
    match &form.node {
        Form::Meta { meta, form: inner } => {
            rewrap_with(meta, replace_target(inner, target), form.span)
        }
        _ => target,
    }
}

/// `^meta form` at `span`.
fn rewrap_with(meta: &SForm, form: SForm, span: Span) -> SForm {
    let node = Form::Meta {
        meta: Box::new(meta.clone()),
        form: Box::new(form),
    };
    Spanned::new(node, span)
}

/// `form` without any metadata.
pub(super) fn strip(form: &SForm) -> SForm {
    Spanned::new(form.node.strip_meta().clone(), form.span)
}

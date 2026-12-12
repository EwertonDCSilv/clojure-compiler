//! Dot-constructor rewriting for `deftype` (issue #433).
//!
//! `(Name. args)` and `(munged.ns.Name. args)` become calls of the type's
//! internal constructor, qualified by its namespace, everywhere outside quoted
//! data. The table comes from the declarations that [`super::lower`] found.

use super::Located;
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// Each `Name.` and `class.` constructor symbol, mapped to the qualified
/// internal constructor.
pub(super) fn constructor_table(decls: &[Located<'_>]) -> HashMap<String, Name> {
    let mut table = HashMap::new();
    for Located { decl, .. } in decls {
        let target = Name::qualified(decl.ns.clone(), decl.constructor());
        table.insert(format!("{}.", decl.name), target.clone());
        table.insert(format!("{}.", decl.class.clone()), target);
    }
    table
}

/// `form` with every constructor call in `table` rewritten, quoted data aside.
pub(super) fn rewrite_constructors(form: &SForm, table: &HashMap<String, Name>) -> SForm {
    let span = form.span;
    let node = match &form.node {
        Form::List(items) if is_quote(items) => return form.clone(),
        Form::List(items) => Form::List(rewrite_call(items, table)),
        Form::Vector(items) => Form::Vector(rewrite_all(items, table)),
        Form::Set(items) => Form::Set(rewrite_all(items, table)),
        Form::Map(pairs) => Form::Map(
            pairs
                .iter()
                .map(|(k, v)| {
                    (
                        rewrite_constructors(k, table),
                        rewrite_constructors(v, table),
                    )
                })
                .collect(),
        ),
        Form::Meta { meta, form: inner } => Form::Meta {
            meta: meta.clone(),
            form: Box::new(rewrite_constructors(inner, table)),
        },
        other => other.clone(),
    };
    Spanned::new(node, span)
}

/// The items of a call, its head replaced when it is a known constructor.
fn rewrite_call(items: &[SForm], table: &HashMap<String, Name>) -> Vec<SForm> {
    let mut out = rewrite_all(items, table);
    if let Some(Form::Symbol(head)) = items.first().map(|h| &h.node) {
        if let Some(target) = head.ns.is_none().then(|| table.get(&head.name)).flatten() {
            out[0] = Spanned::new(Form::Symbol(target.clone()), items[0].span);
        }
    }
    out
}

/// Every item of `items`, rewritten.
fn rewrite_all(items: &[SForm], table: &HashMap<String, Name>) -> Vec<SForm> {
    items
        .iter()
        .map(|item| rewrite_constructors(item, table))
        .collect()
}

/// Whether `items` is a `(quote form)` call.
fn is_quote(items: &[SForm]) -> bool {
    matches!(items.first().map(|h| &h.node), Some(Form::Symbol(n)) if n.ns.is_none() && n.name == "quote")
}

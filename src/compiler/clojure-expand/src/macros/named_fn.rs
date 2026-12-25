//! Self-reference of a named `fn` (issue #308).
//!
//! `(fn name [params] body)` binds `name` to the function itself inside `body`. The
//! native closure has no handle on itself, so when a body uses its name the form is
//! rewritten through a mutable cell that is filled right after the closure exists:
//!
//! ```text
//! (let* [cell (clojure.core/atom nil)
//!        f    (fn ([params] (let* [name (clojure.core/deref cell)] body)) ...)]
//!   (clojure.core/reset! cell f))
//! ```
//!
//! `reset!` returns the function. Each call reads the cell once; `recur` still
//! targets the method, because the `let*` wraps the whole body. A named `fn` whose
//! body never uses its name keeps the plain unnamed form.

use super::{auto_gensym, Gensym};
use crate::core_symbol;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Whether `form` mentions the unqualified symbol `name`; also used by
/// [`super::letfn`].
pub(crate) fn mentions(form: &SForm, name: &str) -> bool {
    match form.node.strip_meta() {
        Form::Symbol(n) => n.ns.is_none() && n.name == name,
        Form::List(items) | Form::Vector(items) | Form::Set(items) => {
            items.iter().any(|item| mentions(item, name))
        }
        Form::Map(pairs) => pairs
            .iter()
            .any(|(k, v)| mentions(k, name) || mentions(v, name)),
        _ => false,
    }
}

/// Rewrites `(fn name ...)` whose body uses `name`, or returns `None`.
pub fn expand(head: &str, args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    if head != "fn" {
        return None;
    }
    let (first, methods) = args.split_first()?;
    let Form::Symbol(name) = first.node.strip_meta() else {
        return None;
    };
    if name.ns.is_some() || !methods.iter().any(|m| mentions(m, &name.name)) {
        return None;
    }
    let sym = |text: &str| Spanned::new(Form::sym(text), span);
    let core = |text: &str| Spanned::new(Form::Symbol(Name::qualified("clojure.core", text)), span);
    let list = |items: Vec<SForm>| Spanned::new(Form::List(items), span);
    let vector = |items: Vec<SForm>| Spanned::new(Form::Vector(items), span);
    let cell = sym(&auto_gensym(gensym, "cell"));
    let function = sym(&auto_gensym(gensym, "self"));
    let binding = vector(vec![first.clone(), list(vec![core("deref"), cell.clone()])]);
    // Wrap one method `[params] body...` so its body sees `name`.
    let wrap = |method: &[SForm]| -> Option<Vec<SForm>> {
        let (params, body) = method.split_first()?;
        let mut inner = vec![sym("let*"), binding.clone()];
        inner.extend(body.iter().cloned());
        Some(vec![params.clone(), list(inner)])
    };
    let rewritten: Vec<SForm> = if matches!(methods.first()?.node.strip_meta(), Form::Vector(_)) {
        wrap(methods)?
    } else {
        let mut arities = Vec::new();
        for method in methods {
            let Form::List(items) = method.node.strip_meta() else {
                return None;
            };
            arities.push(list(wrap(items)?));
        }
        arities
    };
    let mut anonymous = vec![core_symbol("fn", span)];
    anonymous.extend(rewritten);
    let bindings = vector(vec![
        cell.clone(),
        list(vec![core("atom"), Spanned::new(Form::Nil, span)]),
        function.clone(),
        list(anonymous),
    ]);
    Some(list(vec![
        sym("let*"),
        bindings,
        list(vec![core("reset!"), cell, function]),
    ]))
}

#[cfg(test)]
#[path = "../../tests/unit/macros/named_fn/mod.rs"]
mod tests;

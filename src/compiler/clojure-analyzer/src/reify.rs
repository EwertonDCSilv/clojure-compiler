//! `reify` of `clojure.lang.IReduceInit` (issue #462).
//!
//! `(reify clojure.lang.IReduceInit (reduce [this f init] body...))` becomes a
//! host object of class `clojure.lang.IReduceInit` whose slot 0 is the method as
//! a closure of `[f init]`; `reduce` with an init value calls it, as
//! `clojure.core/reduce` reaches `IReduceInit.reduce`. When the body mentions
//! `this`, the closure reads the object from a cell filled right after it is
//! created, as a self-referring named `fn` does ([`crate::named_fn`]):
//!
//! ```text
//! (let* [cell (clojure.core/atom nil)]
//!   (clojure.core/reset! cell
//!     (clojure.core/__cljn-host-object (quote clojure.lang.IReduceInit)
//!       [(fn [f init] (let* [this (clojure.core/deref cell)] body...))])))
//! ```
//!
//! The special form `(reify* [clojure.lang.IReduceInit] (reduce [this f init]
//! body...))`, which the JVM `reify` macro emits, has the same lowering
//! (issue #730).
//!
//! Any other interface, method or arity stays unexpanded; the analyzer then
//! reports the unsupported `reify` or `reify*` by its interface.

use crate::core_names::core_symbol;
use crate::destructure::Gensym;
use crate::named_fn::mentions;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The class of reified `IReduceInit` objects, which `reduce` recognizes.
pub(crate) const REDUCE_INIT_CLASS: &str = "clojure.lang.IReduceInit";

/// Whether `form` names `clojure.lang.IReduceInit`, qualified or by its
/// default-imported short name.
fn is_reduce_init(form: &SForm) -> bool {
    match form.node.strip_meta() {
        Form::Symbol(n) if n.ns.is_none() => n.name == REDUCE_INIT_CLASS || n.name == "IReduceInit",
        _ => false,
    }
}

/// The `this` parameter, the `[f init]` parameters and the body of
/// `(reduce [this f init] body...)`, or `None`.
fn reduce_method(form: &SForm) -> Option<(&SForm, Vec<SForm>, &[SForm])> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let (name, rest) = items.split_first()?;
    let (params, body) = rest.split_first()?;
    let is_reduce =
        matches!(name.node.strip_meta(), Form::Symbol(n) if n.ns.is_none() && n.name == "reduce");
    let Form::Vector(ps) = params.node.strip_meta() else {
        return None;
    };
    if !is_reduce || ps.len() != 3 {
        return None;
    }
    Some((&ps[0], ps[1..].to_vec(), body))
}

/// The diagnostic of a `reify` that [`expand`] does not support, naming its
/// first interface.
pub(crate) fn unsupported_message(args: &[SForm]) -> String {
    let interface = args
        .first()
        .map_or_else(|| "(nenhuma)".to_string(), |f| f.node.to_string());
    format!(
        "reify não suportado para {interface}: só clojure.lang.IReduceInit com \
         (reduce [this f init] ...)"
    )
}

/// The diagnostic of a `reify*` that [`expand`] does not support, naming its
/// interface vector.
pub(crate) fn star_unsupported_message(args: &[SForm]) -> String {
    let interfaces = args
        .first()
        .map_or_else(|| "(nenhuma)".to_string(), |f| f.node.to_string());
    format!(
        "reify* não suportado para {interfaces}: só [clojure.lang.IReduceInit] com \
         (reduce [this f init] ...)"
    )
}

/// The interface and the single method of a `reify` or `reify*` call, or `None`
/// for another head or shape.
fn interface_and_method<'a>(head: &str, args: &'a [SForm]) -> Option<(&'a SForm, &'a SForm)> {
    match (head, args) {
        ("reify", [interface, method]) => Some((interface, method)),
        ("reify*", [interfaces, method]) => match interfaces.node.strip_meta() {
            Form::Vector(items) if items.len() == 1 => Some((&items[0], method)),
            _ => None,
        },
        _ => None,
    }
}

/// Rewrites `(reify clojure.lang.IReduceInit (reduce [this f init] body...))` or
/// `(reify* [clojure.lang.IReduceInit] (reduce [this f init] body...))`, or
/// returns `None` for another head, interface or shape.
pub(crate) fn expand(
    head: &str,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Option<SForm> {
    let (interface, method) = interface_and_method(head, args)?;
    if !is_reduce_init(interface) {
        return None;
    }
    let (this, params, body) = reduce_method(method)?;
    let sym = |text: &str| Spanned::new(Form::sym(text), span);
    let core = |text: &str| Spanned::new(Form::Symbol(Name::qualified("clojure.core", text)), span);
    let list = |items: Vec<SForm>| Spanned::new(Form::List(items), span);
    let vector = |items: Vec<SForm>| Spanned::new(Form::Vector(items), span);
    let this_name = match this.node.strip_meta() {
        Form::Symbol(n) if n.ns.is_none() => Some(n.name.as_str()),
        _ => None,
    };
    let uses_this = this_name.is_some_and(|n| body.iter().any(|f| mentions(f, n)));
    let cell = uses_this.then(|| sym(&gensym("cell")));
    let mut function = vec![core_symbol("fn", span), vector(params)];
    match &cell {
        Some(cell) => {
            let binding = vector(vec![this.clone(), list(vec![core("deref"), cell.clone()])]);
            let mut inner = vec![sym("let*"), binding];
            inner.extend(body.iter().cloned());
            function.push(list(inner));
        }
        None => function.extend(body.iter().cloned()),
    }
    let object = list(vec![
        core("__cljn-host-object"),
        list(vec![sym("quote"), sym(REDUCE_INIT_CLASS)]),
        vector(vec![list(function)]),
    ]);
    Some(match cell {
        Some(cell) => list(vec![
            sym("let*"),
            vector(vec![
                cell.clone(),
                list(vec![core("atom"), Spanned::new(Form::Nil, span)]),
            ]),
            list(vec![core("reset!"), cell, object]),
        ]),
        None => object,
    })
}

#[cfg(test)]
#[path = "../tests/unit/reify/mod.rs"]
mod tests;

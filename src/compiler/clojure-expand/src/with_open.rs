//! `with-open`, lowered to nested `let*` bindings with `try`/`finally`
//! cleanups, which the analyzer and the bootstrap interpreter share (#1358).
//!
//! `(with-open [r1 e1 r2 e2] body...)` becomes
//! `(let* [r1 e1] (try (let* [r2 e2] (try body... (finally (close r2))))
//! (finally (close r1))))`, so the resources close in reverse acquisition
//! order, also on an exceptional exit, as the Clojure 1.12.5 macro does. The
//! caller names the closing function: the compiled core's
//! `__cljn-with-open-close` when it is available. Without bindings the
//! lowering is the body itself.

use clojure_span::Span;
use clojure_syntax::{Form, SForm};

/// The grammar error of a `with-open` call: its Portuguese message and span.
pub type WithOpenError = (&'static str, Span);

/// The forms `(with-open bindings body...)` with operands `args` at `span`
/// lowers to: one nested `let*` form, or the body forms without bindings.
/// Each resource is closed by calling `closer` on it.
///
/// # Errors
///
/// A first operand that is not a vector, an odd number of binding forms, or
/// a binding target that is not a symbol, at the span of the offending form.
pub fn lower(args: &[SForm], span: Span, closer: &Form) -> Result<Vec<SForm>, WithOpenError> {
    let pairs = binding_pairs(args, span)?;
    let sf = |form: Form| SForm::new(form, span);
    let mut body: Vec<SForm> = args[1..].to_vec();
    for (name, resource) in pairs.into_iter().rev() {
        let close_call = sf(Form::List(vec![sf(closer.clone()), name.clone()]));
        let finally = sf(Form::List(vec![sf(Form::sym("finally")), close_call]));
        let mut try_items = vec![sf(Form::sym("try"))];
        try_items.extend(body);
        try_items.push(finally);
        body = vec![sf(Form::List(vec![
            sf(Form::sym("let*")),
            sf(Form::Vector(vec![name, resource])),
            sf(Form::List(try_items)),
        ]))];
    }
    Ok(body)
}

/// The `(name resource)` binding pairs of the first operand of `args`.
///
/// # Errors
///
/// As [`lower`].
fn binding_pairs(args: &[SForm], span: Span) -> Result<Vec<(SForm, SForm)>, WithOpenError> {
    let first = args
        .first()
        .ok_or(("with-open requer vetor de bindings", span))?;
    let Form::Vector(binds) = first.node.strip_meta() else {
        return Err(("with-open requer vetor de bindings", span));
    };
    if binds.len() % 2 != 0 {
        return Err(("with-open: bindings em pares", span));
    }
    binds
        .chunks(2)
        .map(|pair| match pair[0].node.strip_meta() {
            Form::Symbol(_) => Ok((pair[0].clone(), pair[1].clone())),
            _ => Err(("with-open: alvo deve ser um símbolo", pair[0].span)),
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/with_open/mod.rs"]
mod tests;

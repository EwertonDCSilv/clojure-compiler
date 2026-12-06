//! Imperative loop macros `dotimes` and `while` (issue #349).
//!
//! Core-macro expansion calls [`expand`] before semantic analysis. Both follow
//! the Clojure 1.12.5 macros and return nil:
//!
//! - `(dotimes [i n] body...)` evaluates `n` once, coerced with `long`, and runs
//!   the body for `i` from 0 below it: `(let* [n# (long n)] (loop* [i 0] (if (<
//!   i n#) (do body... (recur (inc i))))))`. The binding name must be a symbol, as
//!   in Clojure (no destructuring).
//! - `(while test body...)` is `(loop* [] (if test (do body... (recur))))`.
//!
//! A malformed call returns `None` and stays unexpanded, so the analyzer reports
//! it as an unresolved call.

use crate::destructure::Gensym;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Expands `dotimes` or `while`, or returns `None` for any other name or a
/// malformed call.
pub(crate) fn expand(
    name: &str,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Option<SForm> {
    match name {
        "dotimes" => dotimes(args, span, gensym),
        "while" => while_loop(args, span),
        _ => None,
    }
}

/// A list form at `span`.
fn list(items: Vec<SForm>, span: Span) -> SForm {
    Spanned::new(Form::List(items), span)
}

/// A symbol form at `span`.
fn symbol(name: &str, span: Span) -> SForm {
    Spanned::new(Form::sym(name), span)
}

/// A `clojure.core` function symbol at `span`, immune to local shadowing.
fn core(name: &str, span: Span) -> SForm {
    Spanned::new(Form::Symbol(Name::qualified("clojure.core", name)), span)
}

/// `(if test (do body... step))`: run `body` then `step` while `test` holds.
fn repeat_while(test: SForm, body: &[SForm], step: SForm, span: Span) -> SForm {
    let mut block = vec![symbol("do", span)];
    block.extend(body.iter().cloned());
    block.push(step);
    list(vec![symbol("if", span), test, list(block, span)], span)
}

/// Expands `(dotimes [i n] body...)`; `None` unless the bindings are a vector of
/// one simple symbol and one expression.
fn dotimes(args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    let (bindings, body) = args.split_first()?;
    let Form::Vector(pair) = bindings.node.strip_meta() else {
        return None;
    };
    let [index, count] = pair.as_slice() else {
        return None;
    };
    if !matches!(index.node.strip_meta(), Form::Symbol(n) if n.ns.is_none()) {
        return None;
    }
    let limit = symbol(&gensym("dotimes"), span);
    let coerced = list(vec![core("long", span), count.clone()], span);
    let test = list(vec![core("<", span), index.clone(), limit.clone()], span);
    let next = list(vec![core("inc", span), index.clone()], span);
    let step = list(vec![symbol("recur", span), next], span);
    let start = Spanned::new(Form::Int(0), span);
    let looped = list(
        vec![
            symbol("loop*", span),
            Spanned::new(Form::Vector(vec![index.clone(), start]), span),
            repeat_while(test, body, step, span),
        ],
        span,
    );
    let outer = Spanned::new(Form::Vector(vec![limit, coerced]), span);
    Some(list(vec![symbol("let*", span), outer, looped], span))
}

/// Expands `(while test body...)`; `None` without a test.
fn while_loop(args: &[SForm], span: Span) -> Option<SForm> {
    let (test, body) = args.split_first()?;
    let step = list(vec![symbol("recur", span)], span);
    Some(list(
        vec![
            symbol("loop*", span),
            Spanned::new(Form::Vector(Vec::new()), span),
            repeat_while(test.clone(), body, step, span),
        ],
        span,
    ))
}

#[cfg(test)]
#[path = "../tests/unit/loops/mod.rs"]
mod tests;

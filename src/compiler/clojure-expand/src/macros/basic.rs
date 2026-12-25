//! The basic core macros: `when`, `when-not`, `if-not`, `cond`, `and`, `or`,
//! `->`, `->>`, `doto`, and the variadic `dissoc`.
//!
//! [`expand`] rewrites one call into special forms and core calls, following the
//! Clojure 1.12.5 macro:
//!
//! - `when`/`when-not` wrap the body in `do` under `if`; `if-not` tests
//!   `(clojure.core/not test)`, and without an else branch is the
//!   three-operand `clojure.core/if-not` with a nil one;
//! - `cond` tests its first pair and recurs on `clojure.core/cond` with the
//!   rest, and `(cond)` is nil; an odd number of operands stays unexpanded;
//! - `and`/`or` bind the first operand once to a generated local with
//!   `clojure.core/let` and recur on `clojure.core/and`/`or` with the rest;
//! - `->`/`->>` insert the value first or last in each step ([`thread_into`]);
//! - `doto` binds the object once with `clojure.core/let`, threads it first
//!   into each step and returns it;
//! - `(dissoc m)` is `m`, and several keys nest one-key `dissoc` calls, because
//!   the `dissoc` primitive removes one key (issue #274).
//!
//! Each expansion is the one step the JVM's macro takes, so `macroexpand-1`
//! in a macro body returns the JVM's form (#1153); the consumers expand the
//! result again until no core macro remains.
//!
//! Every generated form takes the span of the call. A malformed call returns
//! `None` and stays unexpanded, so semantic analysis reports it.

use super::{auto_gensym, Gensym};
use crate::core_symbol;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};

/// Expands one basic core macro call, or returns `None` for another name or a
/// malformed call. `gensym` names the locals of `and`, `or` and `doto`.
pub fn expand(name: &str, args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    match name {
        "when" => when(args, false, span),
        "when-not" => when(args, true, span),
        "if-not" => if_not(args, span),
        "cond" => cond(args, span),
        "and" => short_circuit(args, Connective::And, span, gensym),
        "or" => short_circuit(args, Connective::Or, span, gensym),
        "->" => thread(args, true, span),
        "->>" => thread(args, false, span),
        "dissoc" => dissoc(args, span),
        "doto" => doto(args, span, gensym),
        _ => None,
    }
}

/// Inserts `expr` first for `->` or last for `->>` in one threading step.
///
/// A list step keeps its head and receives `expr` as its first or last operand;
/// any other step becomes the call `(step expr)`. The result takes `span`.
pub fn thread_into(step: &SForm, expr: SForm, first: bool, span: Span) -> SForm {
    match step.node.strip_meta() {
        Form::List(items) if !items.is_empty() => {
            let head = items[0].clone();
            let mut v = vec![head];
            if first {
                v.push(expr);
                v.extend(items[1..].iter().cloned());
            } else {
                v.extend(items[1..].iter().cloned());
                v.push(expr);
            }
            Spanned::new(Form::List(v), span)
        }
        _ => Spanned::new(Form::List(vec![step.clone(), expr]), span),
    }
}

/// Which short-circuit macro is expanded.
#[derive(Clone, Copy)]
enum Connective {
    And,
    Or,
}

impl Connective {
    /// The macro's name, also the prefix of its generated local.
    fn name(self) -> &'static str {
        match self {
            Connective::And => "and",
            Connective::Or => "or",
        }
    }
}

/// The unqualified symbol `name` at `span`.
fn sym(name: &str, span: Span) -> SForm {
    Spanned::new(Form::sym(name), span)
}

/// The list `items` at `span`.
fn list(items: Vec<SForm>, span: Span) -> SForm {
    Spanned::new(Form::List(items), span)
}

/// The `nil` literal at `span`.
fn nil(span: Span) -> SForm {
    Spanned::new(Form::Nil, span)
}

/// `(do body...)` from the operands after the test.
fn do_body(body: &[SForm], span: Span) -> SForm {
    let mut items = vec![sym("do", span)];
    items.extend(body.iter().cloned());
    list(items, span)
}

/// `(when test body...)` or, when `negated`, `(when-not test body...)`.
fn when(args: &[SForm], negated: bool, span: Span) -> Option<SForm> {
    let test = args.first()?.clone();
    let body = do_body(&args[1..], span);
    let mut items = vec![sym("if", span), test];
    if negated {
        items.push(nil(span));
    }
    items.push(body);
    Some(list(items, span))
}

/// `(if-not test then else)` as `(if (clojure.core/not test) then else)`,
/// and `(if-not test then)` as `(clojure.core/if-not test then nil)`.
fn if_not(args: &[SForm], span: Span) -> Option<SForm> {
    match args {
        [test, then] => Some(list(
            vec![
                core_symbol("if-not", span),
                test.clone(),
                then.clone(),
                nil(span),
            ],
            span,
        )),
        [test, then, els] => {
            let negated = list(vec![core_symbol("not", span), test.clone()], span);
            Some(list(
                vec![sym("if", span), negated, then.clone(), els.clone()],
                span,
            ))
        }
        _ => None,
    }
}

/// `(cond test expr rest...)` as `(if test expr (clojure.core/cond rest...))`,
/// and `(cond)` as nil.
fn cond(args: &[SForm], span: Span) -> Option<SForm> {
    if args.len() & 1 != 0 {
        return None; // Let semantic analysis report malformed cond.
    }
    let [test, expr, rest @ ..] = args else {
        return Some(nil(span));
    };
    let mut remaining = vec![core_symbol("cond", span)];
    remaining.extend(rest.iter().cloned());
    Some(list(
        vec![
            sym("if", span),
            test.clone(),
            expr.clone(),
            list(remaining, span),
        ],
        span,
    ))
}

/// `(and ...)` or `(or ...)`: the identity for no operands, the operand itself
/// for one, otherwise a `clojure.core/let` that tests the first operand once.
fn short_circuit(
    args: &[SForm],
    connective: Connective,
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Option<SForm> {
    match (args.len(), connective) {
        (0, Connective::And) => return Some(Spanned::new(Form::Bool(true), span)),
        (0, Connective::Or) => return Some(nil(span)),
        (1, _) => return Some(args[0].clone()),
        _ => {}
    }
    let g = auto_gensym(gensym, connective.name());
    let local = Spanned::new(Form::sym(&g), span);
    let mut rest = vec![core_symbol(connective.name(), span)];
    rest.extend(args[1..].iter().cloned());
    let rest = list(rest, span);
    let binding = Spanned::new(Form::Vector(vec![local.clone(), args[0].clone()]), span);
    let (then, els) = match connective {
        Connective::And => (rest, local.clone()),
        Connective::Or => (local.clone(), rest),
    };
    let test = list(vec![sym("if", span), local, then, els], span);
    Some(list(vec![core_symbol("let", span), binding, test], span))
}

/// `(-> x steps...)` when `first`, otherwise `(->> x steps...)`.
fn thread(args: &[SForm], first: bool, span: Span) -> Option<SForm> {
    let mut expr = args.first()?.clone();
    for step in &args[1..] {
        expr = thread_into(step, expr, first, span);
    }
    Some(expr)
}

/// `(dissoc m)` as `m`, and `(dissoc m k1 k2 ...)` as nested one-key calls;
/// the one-key call itself is a primitive and stays unexpanded.
fn dissoc(args: &[SForm], span: Span) -> Option<SForm> {
    match args.len() {
        1 => Some(args[0].clone()),
        n if n > 2 => {
            let mut form = list(
                vec![
                    core_symbol("dissoc", span),
                    args[0].clone(),
                    args[1].clone(),
                ],
                span,
            );
            for key in &args[2..] {
                form = list(vec![core_symbol("dissoc", span), form, key.clone()], span);
            }
            Some(form)
        }
        _ => None,
    }
}

/// `(doto obj steps...)`: binds `obj` once, threads it first into each step and
/// returns it.
fn doto(args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    let obj = args.first()?.clone();
    let g = gensym("G__");
    let local = Spanned::new(Form::sym(&g), span);
    let binding = Spanned::new(Form::Vector(vec![local.clone(), obj]), span);
    let mut body = vec![core_symbol("let", span), binding];
    for step in &args[1..] {
        body.push(thread_into(step, local.clone(), true, span));
    }
    body.push(local);
    Some(list(body, span))
}

#[cfg(test)]
#[path = "../../tests/unit/macros/basic/mod.rs"]
mod tests;

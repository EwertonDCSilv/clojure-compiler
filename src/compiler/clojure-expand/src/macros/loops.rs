//! Imperative loop macros `dotimes` and `while` (issue #349), and the array
//! loops `areduce` and `amap` (#999).
//!
//! Core-macro expansion calls [`expand`] before semantic analysis. Each follows
//! the Clojure 1.12.5 macro; `dotimes` and `while` return nil:
//!
//! - `(dotimes [i n] body...)` evaluates `n` once, coerced with `long`, and runs
//!   the body for `i` from 0 below it: `(let [n# (long n)] (loop [i 0] (when (<
//!   i n#) body... (recur (unchecked-inc i)))))`, with `clojure.core/` heads, the
//!   JVM's step (#1232). The binding name must be a symbol, as in Clojure (no
//!   destructuring).
//! - `(while test body...)` is `(clojure.core/loop [] (clojure.core/when test
//!   body... (recur)))`.
//!
//! `dotimes` and `while` take the one step the JVM's macro takes (#1153).
//! - `(areduce a idx ret init expr)` evaluates `a` once and loops `idx` over its
//!   `alength`, rebinding `ret` to `expr` from `init`: `(let* [a# a l# (alength
//!   a#)] (loop* [idx 0 ret init] (if (< idx l#) (recur (inc idx) expr) ret)))`.
//!   The JVM steps with `unchecked-inc-int`, which has no native counterpart;
//!   `inc` gives the same values below an array's length.
//! - `(amap a idx ret expr)` binds `ret` to `(aclone a#)`, stores `expr` at each
//!   `idx` with `aset`, stepping with `unchecked-inc`, and returns `ret`.
//!
//! The index and result names must be simple symbols. As on the JVM, `expr`
//! sees the array through the caller's own `a` form, not through `a#`.
//!
//! A malformed call returns `None` and stays unexpanded, so the analyzer reports
//! it as an unresolved call.

use super::{auto_gensym, Gensym};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Expands `dotimes` or `while`, or returns `None` for any other name or a
/// malformed call.
pub fn expand(name: &str, args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    match name {
        "dotimes" => dotimes(args, span, gensym),
        "while" => while_loop(args, span),
        "areduce" => areduce(args, span, gensym),
        "amap" => amap(args, span, gensym),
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

/// `(clojure.core/when test body... step)`: run `body` then `step` while
/// `test` holds.
fn repeat_while(test: SForm, body: &[SForm], step: SForm, span: Span) -> SForm {
    let mut block = vec![core("when", span), test];
    block.extend(body.iter().cloned());
    block.push(step);
    list(block, span)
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
    let limit = symbol(&auto_gensym(gensym, "n"), span);
    let coerced = list(vec![core("long", span), count.clone()], span);
    let test = list(vec![core("<", span), index.clone(), limit.clone()], span);
    let next = list(vec![core("unchecked-inc", span), index.clone()], span);
    let step = list(vec![symbol("recur", span), next], span);
    let start = Spanned::new(Form::Int(0), span);
    let looped = list(
        vec![
            core("loop", span),
            Spanned::new(Form::Vector(vec![index.clone(), start]), span),
            repeat_while(test, body, step, span),
        ],
        span,
    );
    let outer = Spanned::new(Form::Vector(vec![limit, coerced]), span);
    Some(list(vec![core("let", span), outer, looped], span))
}

/// Expands `(while test body...)`; `None` without a test.
fn while_loop(args: &[SForm], span: Span) -> Option<SForm> {
    let (test, body) = args.split_first()?;
    let step = list(vec![symbol("recur", span)], span);
    Some(list(
        vec![
            core("loop", span),
            Spanned::new(Form::Vector(Vec::new()), span),
            repeat_while(test.clone(), body, step, span),
        ],
        span,
    ))
}

/// Whether `form` is a simple, unqualified symbol.
fn simple_symbol(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Symbol(n) if n.ns.is_none())
}

/// The array of an array loop bound once, with its length.
struct ArrayLoop {
    /// The local holding the array.
    array: SForm,
    /// The local holding `(alength array)`.
    length: SForm,
    /// `[array# a length# (alength array#)]`, the head of the outer `let*`.
    bindings: Vec<SForm>,
}

impl ArrayLoop {
    /// Binds array form `source` and its length to fresh locals.
    fn new(source: &SForm, span: Span, gensym: &mut Gensym<'_>) -> Self {
        let array = symbol(&auto_gensym(gensym, "array"), span);
        let length = symbol(&auto_gensym(gensym, "length"), span);
        let measured = list(vec![core("alength", span), array.clone()], span);
        let bindings = vec![array.clone(), source.clone(), length.clone(), measured];
        Self {
            array,
            length,
            bindings,
        }
    }

    /// `(< idx length#)`.
    fn in_bounds(&self, index: &SForm, span: Span) -> SForm {
        list(
            vec![core("<", span), index.clone(), self.length.clone()],
            span,
        )
    }

    /// `(let* [bindings...] body)`.
    fn wrap(self, body: SForm, span: Span) -> SForm {
        let head = Spanned::new(Form::Vector(self.bindings), span);
        list(vec![symbol("let*", span), head, body], span)
    }
}

/// Expands `(areduce a idx ret init expr)`; `None` unless it has five arguments
/// and `idx` and `ret` are simple symbols.
fn areduce(args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    let [source, index, result, init, expr] = args else {
        return None;
    };
    if !simple_symbol(index) || !simple_symbol(result) {
        return None;
    }
    let array = ArrayLoop::new(source, span, gensym);
    let next = list(vec![core("inc", span), index.clone()], span);
    let step = list(vec![symbol("recur", span), next, expr.clone()], span);
    let test = array.in_bounds(index, span);
    let start = Spanned::new(Form::Int(0), span);
    let state = vec![index.clone(), start, result.clone(), init.clone()];
    let looped = list(
        vec![
            symbol("loop*", span),
            Spanned::new(Form::Vector(state), span),
            list(vec![symbol("if", span), test, step, result.clone()], span),
        ],
        span,
    );
    Some(array.wrap(looped, span))
}

/// Expands `(amap a idx ret expr)`; `None` unless it has four arguments and
/// `idx` and `ret` are simple symbols.
fn amap(args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    let [source, index, result, expr] = args else {
        return None;
    };
    if !simple_symbol(index) || !simple_symbol(result) {
        return None;
    }
    let mut array = ArrayLoop::new(source, span, gensym);
    let copy = list(vec![core("aclone", span), array.array.clone()], span);
    array.bindings.extend([result.clone(), copy]);
    let store = list(
        vec![
            core("aset", span),
            result.clone(),
            index.clone(),
            expr.clone(),
        ],
        span,
    );
    let next = list(vec![core("unchecked-inc", span), index.clone()], span);
    let step = list(vec![symbol("recur", span), next], span);
    let test = array.in_bounds(index, span);
    let body = list(vec![symbol("do", span), store, step], span);
    let start = Spanned::new(Form::Int(0), span);
    let looped = list(
        vec![
            symbol("loop*", span),
            Spanned::new(Form::Vector(vec![index.clone(), start]), span),
            list(vec![symbol("if", span), test, body, result.clone()], span),
        ],
        span,
    );
    Some(array.wrap(looped, span))
}

#[cfg(test)]
#[path = "../../tests/unit/macros/loops/mod.rs"]
mod tests;

//! The `condp` macro of the build-time interpreter (#1055).
//!
//! `(condp pred expr clause...)` expands as in Clojure/JVM 1.12.5. `pred` and
//! `expr` are evaluated once, in that order, into generated locals. Each
//! clause `test result` yields `result` when `(pred test expr)` is truthy;
//! `test :>> f` yields `(f (pred test expr))`; a final lone form is the
//! default. Without a default, no matching clause is an error with the JVM
//! message `No matching clause: <expr>`, raised by the `__condp-no-match`
//! native, since the interpreter has no `throw`.

use crate::Interp;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use clojure_value::{print_str, NativeFn, Value};

/// Name of the native that reports a `condp` without a matching clause.
const NO_MATCH: &str = "__condp-no-match";

/// Installs the native that reports a `condp` without a matching clause.
pub(crate) fn install(it: &mut Interp) {
    let no_match = NativeFn::new(NO_MATCH, |args: &[Value]| {
        let value = args.first().map_or_else(String::new, |value| match value {
            Value::Nil => String::new(),
            other => print_str(other),
        });
        Err(format!("No matching clause: {value}"))
    });
    it.define(NO_MATCH, Value::Native(no_match));
}

/// Expands `(condp pred expr clause...)` given its arguments, or `None` when
/// `pred` or `expr` is missing.
pub(crate) fn expand(it: &mut Interp, args: &[SForm], span: Span) -> Option<SForm> {
    let [pred, expr, clauses @ ..] = args else {
        return None;
    };
    let pred_local = Spanned::new(Form::sym(&it.next_gensym("pred")), span);
    let expr_local = Spanned::new(Form::sym(&it.next_gensym("expr")), span);
    let mut cx = Expansion {
        it,
        span,
        pred: pred_local,
        expr: expr_local,
    };
    let bindings = vec![cx.pred.clone(), pred.clone(), cx.expr.clone(), expr.clone()];
    let body = cx.clauses(clauses);
    Some(cx.list(vec![
        cx.sym("let*"),
        Spanned::new(Form::Vector(bindings), span),
        body,
    ]))
}

/// State of one `condp` expansion: the generated `pred` and `expr` locals.
struct Expansion<'i> {
    it: &'i mut Interp,
    span: Span,
    pred: SForm,
    expr: SForm,
}

impl Expansion<'_> {
    /// The form testing `clauses` in order.
    fn clauses(&mut self, clauses: &[SForm]) -> SForm {
        match clauses {
            [] => self.list(vec![self.sym(NO_MATCH), self.expr.clone()]),
            [default] => default.clone(),
            [test, arrow, f, rest @ ..] if is_arrow(arrow) => self.arrow(test, f, rest),
            [test, result, rest @ ..] => {
                let otherwise = self.clauses(rest);
                let check = self.test(test);
                self.list(vec![self.sym("if"), check, result.clone(), otherwise])
            }
        }
    }

    /// `test :>> f`: `(let* [t (pred test expr)] (if t (f t) otherwise))`.
    fn arrow(&mut self, test: &SForm, f: &SForm, rest: &[SForm]) -> SForm {
        let otherwise = self.clauses(rest);
        let local = self.local("test");
        let check = self.test(test);
        let call = self.list(vec![f.clone(), local.clone()]);
        let choice = self.list(vec![self.sym("if"), local.clone(), call, otherwise]);
        let binding = Spanned::new(Form::Vector(vec![local, check]), self.span);
        self.list(vec![self.sym("let*"), binding, choice])
    }

    /// `(pred test expr)`.
    fn test(&self, test: &SForm) -> SForm {
        self.list(vec![self.pred.clone(), test.clone(), self.expr.clone()])
    }

    /// A fresh local named after `prefix`.
    fn local(&mut self, prefix: &str) -> SForm {
        let name = self.it.next_gensym(prefix);
        Spanned::new(Form::sym(&name), self.span)
    }

    /// The symbol `name` at the call's span.
    fn sym(&self, name: &str) -> SForm {
        Spanned::new(Form::sym(name), self.span)
    }

    /// A list of `items` at the call's span.
    fn list(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::List(items), self.span)
    }
}

/// Whether `form` is the `:>>` keyword.
fn is_arrow(form: &SForm) -> bool {
    matches!(&form.node, Form::Keyword(name) if name.ns.is_none() && name.name == ">>")
}

#[cfg(test)]
#[path = "../tests/unit/condp/mod.rs"]
mod tests;

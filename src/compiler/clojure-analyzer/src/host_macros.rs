//! Core macros over host facilities: the clock, method calls, monitors and Var
//! roots (`time`, `memfn`, `locking` and `with-redefs`, issue #999).
//!
//! Core-macro expansion calls [`expand`] before semantic analysis. Each follows
//! the Clojure 1.12.5 macro, with locals from the expansion's gensym so they
//! cannot capture the caller's names:
//!
//! - `(time expr)` reads `System/nanoTime` before and after `expr`, prints
//!   `"Elapsed time: <ms> msecs"` with `prn` and returns the value of `expr`.
//! - `(memfn name arg...)` is `(fn [target arg...] (. target (name arg...)))`;
//!   metadata on `name`, such as a type hint, moves to `target`.
//! - `(locking x body...)` evaluates `x` once and then the body. The runtime is
//!   single-threaded (ADR-0023), so no monitor is taken, and unlike the JVM a
//!   nil lock does not throw NullPointerException.
//! - `(with-redefs [var value ...] body...)` is `(with-redefs-fn (hash-map (var
//!   var) value ...) (fn [] body...))`; `clojure.core/with-redefs-fn` sets and
//!   restores the roots.
//!
//! A malformed call returns `None` and stays unexpanded, so the analyzer reports
//! it as an unresolved call.

use crate::destructure::Gensym;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Expands `time`, `memfn`, `locking` or `with-redefs`, or returns `None` for
/// any other name or a malformed call.
pub(crate) fn expand(
    name: &str,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Option<SForm> {
    let mut b = Builder { span, gensym };
    match name {
        "time" => b.time(args),
        "memfn" => b.memfn(args),
        "locking" => b.locking(args),
        "with-redefs" => b.with_redefs(args),
        _ => None,
    }
}

/// Builds spanned forms and fresh locals for one expansion.
struct Builder<'g, 'a> {
    span: Span,
    gensym: &'g mut Gensym<'a>,
}

impl Builder<'_, '_> {
    /// `(time expr)`: the value of `expr`, after printing its elapsed time.
    fn time(&mut self, args: &[SForm]) -> Option<SForm> {
        let [expr] = args else {
            return None;
        };
        let start = self.local("start");
        let value = self.local("value");
        let elapsed = self.list(vec![self.core("-"), self.nano_time(), start.clone()]);
        let millis = self.list(vec![
            self.core("/"),
            self.list(vec![self.core("double"), elapsed]),
            Spanned::new(Form::Float(1_000_000.0), self.span),
        ]);
        let text = self.list(vec![
            self.core("str"),
            self.string("Elapsed time: "),
            millis,
            self.string(" msecs"),
        ]);
        let bindings = self.vector(vec![start, self.nano_time(), value.clone(), expr.clone()]);
        let report = self.list(vec![self.core("prn"), text]);
        Some(self.list(vec![self.core("let"), bindings, report, value]))
    }

    /// `(memfn name arg...)`: a function calling method `name` on its first argument.
    fn memfn(&mut self, args: &[SForm]) -> Option<SForm> {
        let (method, params) = args.split_first()?;
        let (meta, method_name) = match &method.node {
            Form::Meta { meta, form } => (Some(meta.clone()), (**form).clone()),
            _ => (None, method.clone()),
        };
        if !matches!(method_name.node, Form::Symbol(_)) {
            return None;
        }
        let target = self.local("target");
        let hinted = match meta {
            Some(meta) => Spanned::new(
                Form::Meta {
                    meta,
                    form: Box::new(target.clone()),
                },
                self.span,
            ),
            None => target.clone(),
        };
        let call = self.list([vec![method_name], params.to_vec()].concat());
        let invoke = self.list(vec![self.sym("."), target, call]);
        let signature = self.vector([vec![hinted], params.to_vec()].concat());
        Some(self.list(vec![self.core("fn"), signature, invoke]))
    }

    /// `(locking x body...)`: `x` once, then the body's value (nil without one).
    fn locking(&mut self, args: &[SForm]) -> Option<SForm> {
        let (lock, body) = args.split_first()?;
        let mut block = vec![self.sym("do"), lock.clone()];
        match body {
            [] => block.push(Spanned::new(Form::Nil, self.span)),
            _ => block.extend(body.iter().cloned()),
        }
        Some(self.list(block))
    }

    /// `(with-redefs [var value ...] body...)`: the body under temporary roots.
    fn with_redefs(&mut self, args: &[SForm]) -> Option<SForm> {
        let (bindings, body) = args.split_first()?;
        let Form::Vector(pairs) = bindings.node.strip_meta() else {
            return None;
        };
        if pairs.len() % 2 != 0 {
            return None;
        }
        let mut redefs = vec![self.core("hash-map")];
        for pair in pairs.chunks_exact(2) {
            redefs.push(self.list(vec![self.sym("var"), pair[0].clone()]));
            redefs.push(pair[1].clone());
        }
        let thunk = [
            vec![self.core("fn"), self.vector(Vec::new())],
            body.to_vec(),
        ]
        .concat();
        Some(self.list(vec![
            self.core("with-redefs-fn"),
            self.list(redefs),
            self.list(thunk),
        ]))
    }

    /// `(java.lang.System/nanoTime)`.
    fn nano_time(&self) -> SForm {
        let clock = Name::qualified("java.lang.System", "nanoTime");
        self.list(vec![Spanned::new(Form::Symbol(clock), self.span)])
    }

    /// A fresh generated local named after `prefix`.
    fn local(&mut self, prefix: &str) -> SForm {
        let name = (self.gensym)(prefix);
        self.sym(&name)
    }

    /// Unqualified symbol at the expansion span: a special form or a local.
    fn sym(&self, name: &str) -> SForm {
        Spanned::new(Form::sym(name), self.span)
    }

    /// The core symbol `clojure.core/name` at the expansion span.
    fn core(&self, name: &str) -> SForm {
        crate::core_names::core_symbol(name, self.span)
    }

    /// String literal at the expansion span.
    fn string(&self, text: &str) -> SForm {
        Spanned::new(Form::Str(text.into()), self.span)
    }

    /// List form at the expansion span.
    fn list(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::List(items), self.span)
    }

    /// Vector form at the expansion span.
    fn vector(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::Vector(items), self.span)
    }
}

#[cfg(test)]
#[path = "../tests/unit/host_macros/mod.rs"]
mod tests;

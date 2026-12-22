//! Namespace-wide `*unchecked-math*` (#1095).
//!
//! On the JVM, a top-level `(set! *unchecked-math* v)` with a truthy `v`
//! (`true` or `:warn-on-boxed`) makes the compiler emit the arithmetic of the
//! following forms of the file without overflow checks, until a later
//! assignment turns it off; the setting ends with the file. The analyzer
//! tracks the same directive over the top-level forms, in order, and while it
//! is on analyzes the calls it affects as calls to the `unchecked-*` family of
//! the compiled core (#1076):
//!
//! ```text
//! (+ a b c) => (unchecked-add (unchecked-add a b) c)
//! (- x)     => (unchecked-negate x)
//! (inc x)   => (unchecked-inc x)
//! ```
//!
//! The rewrite happens where a call resolves to the core primitive, after the
//! analyzer's own macros (`->`, `when`, ...) have expanded and after locals
//! shadowing `+` have been resolved. `+` passed as a value, as in
//! `(reduce + xs)`, stays checked, as the JVM's unchecked math affects only
//! inlined calls. The JVM's `:warn-on-boxed` warnings are not reported. The
//! directive itself still evaluates to its value (#1001).

use clojure_span::{SourceId, Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

use crate::analysis::Analyzer;
use crate::core_names::names_form;

/// Whether unchecked math is on, and the source file the setting belongs to.
#[derive(Debug, Default)]
pub(crate) struct UncheckedMath {
    enabled: bool,
    source: Option<SourceId>,
}

impl UncheckedMath {
    /// Updates the setting before top-level `form` is analyzed: a new source
    /// file starts checked, and a `(set! *unchecked-math* v)` turns the
    /// setting on unless `v` is `nil` or `false`.
    pub(crate) fn track(&mut self, form: &SForm) {
        if self.source != Some(form.span.source) {
            self.source = Some(form.span.source);
            self.enabled = false;
        }
        if let Some(setting) = flag_setting(form) {
            self.enabled = setting;
        }
    }
}

impl Analyzer<'_> {
    /// The unchecked form of a call of core `name` with `args`, while
    /// unchecked math is on and `name` is an arithmetic operator the JVM
    /// inlines at that arity; `None` otherwise.
    pub(crate) fn unchecked_math_call(
        &self,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Option<SForm> {
        if !self.unchecked_math.enabled {
            return None;
        }
        unchecked_call(operator_of(name)?, args, span)
    }

    /// Runs `analyze` with unchecked math off, for the function that stands
    /// for `+` or another arithmetic primitive used as a value: the JVM's
    /// unchecked math affects only inlined calls (#1095).
    pub(crate) fn checked_math<T>(&mut self, analyze: impl FnOnce(&mut Self) -> T) -> T {
        let enabled = std::mem::replace(&mut self.unchecked_math.enabled, false);
        let result = analyze(self);
        self.unchecked_math.enabled = enabled;
        result
    }
}

/// The truthiness of the value of a `(set! *unchecked-math* v)`, or `None`
/// for any other form. Only `nil` and `false` turn it off.
fn flag_setting(form: &SForm) -> Option<bool> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, target, value] = items.as_slice() else {
        return None;
    };
    let (Form::Symbol(head), Form::Symbol(target)) =
        (head.node.strip_meta(), target.node.strip_meta())
    else {
        return None;
    };
    if !(names_form(head, "set!") && names_form(target, "*unchecked-math*")) {
        return None;
    }
    Some(!matches!(
        value.node.strip_meta(),
        Form::Nil | Form::Bool(false)
    ))
}

/// An arithmetic operator the unchecked mode rewrites.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Operator {
    /// `inc` or `dec`: one operand, to the named unchecked function.
    Unary(&'static str),
    /// `+`, `-` or `*`: two or more operands, folded left; `-` of one operand
    /// is `negate`.
    Binary {
        name: &'static str,
        negate: Option<&'static str>,
    },
}

/// The operator core function `name` is, if the unchecked mode rewrites it.
fn operator_of(name: &str) -> Option<Operator> {
    let binary = |name, negate| Operator::Binary { name, negate };
    match name {
        "+" => Some(binary("unchecked-add", None)),
        "-" => Some(binary("unchecked-subtract", Some("unchecked-negate"))),
        "*" => Some(binary("unchecked-multiply", None)),
        "inc" => Some(Operator::Unary("unchecked-inc")),
        "dec" => Some(Operator::Unary("unchecked-dec")),
        _ => None,
    }
}

/// The unchecked chain of operator `op` over `args`, or `None` for an arity
/// the JVM does not inline unchecked (`(+)`, `(+ x)`, `(* x)`).
fn unchecked_call(op: Operator, args: &[SForm], span: Span) -> Option<SForm> {
    match (op, args) {
        (Operator::Unary(name), [x]) => Some(call(name, vec![x.clone()], span)),
        (
            Operator::Binary {
                negate: Some(name), ..
            },
            [x],
        ) => Some(call(name, vec![x.clone()], span)),
        (Operator::Binary { name, .. }, [first, second, rest @ ..]) => {
            let pair = call(name, vec![first.clone(), second.clone()], span);
            Some(
                rest.iter()
                    .fold(pair, |acc, next| call(name, vec![acc, next.clone()], span)),
            )
        }
        _ => None,
    }
}

/// `(clojure.core/name args...)`.
fn call(name: &str, args: Vec<SForm>, span: Span) -> SForm {
    let head = Spanned::new(Form::Symbol(Name::qualified("clojure.core", name)), span);
    let mut items = Vec::with_capacity(args.len() + 1);
    items.push(head);
    items.extend(args);
    Spanned::new(Form::List(items), span)
}

#[cfg(test)]
#[path = "../tests/unit/unchecked_math/mod.rs"]
mod tests;

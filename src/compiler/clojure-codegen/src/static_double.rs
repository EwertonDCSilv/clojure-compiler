//! Static doubles of the direct pipeline (#1473, #1508).
//!
//! The JVM's compiler types an expression as a primitive `double` when it is
//! a double literal, the arithmetic of such an operand, or a `let` or `loop`
//! local bound to one. `/` picks its method from those types: with a double
//! operand, `divide(double, …)` divides in IEEE 754, so a zero divisor gives
//! an infinity or NaN; with two operands of unknown type, `divide(Object,
//! Object)` throws ArithmeticException "Divide by zero". The direct pipeline
//! reproduces the choice with [`StaticDoubles`], which the method body
//! computes once before it is lowered.
//!
//! A `let` local is a double when its initializer is one. A `loop` local is
//! a double when its initializer is one and every `recur` of that loop passes
//! a double in its position, the fixpoint the JVM reaches by analyzing the
//! loop again with the mismatched locals boxed. A parameter, a capture and the
//! value of a nested `loop` or `if` are not doubles, as on the JVM's direct
//! analysis; the integral pipeline infers its doubles from the IR instead
//! (`clojure-ir`'s `DoubleFlow`).

use crate::locals_clearing::for_each_child;
use clojure_analyzer::{Ast, Callee, Prim};
use std::collections::HashSet;

/// The arithmetic primitives whose result is a double when one operand is.
const DOUBLE_ARITHMETIC: [Prim; 6] = [
    Prim::Add,
    Prim::Sub,
    Prim::Mul,
    Prim::Div,
    Prim::Inc,
    Prim::Dec,
];

/// The `let` and `loop` slots of one method body that are primitive doubles.
///
/// INVARIANT: the slots belong to one method body, whose slot numbers are
/// unique; a lambda's body is another method and has its own set.
#[derive(Debug, Default)]
pub(crate) struct StaticDoubles(HashSet<u32>);

impl StaticDoubles {
    /// The double slots of `body`, a method body.
    pub(crate) fn of(body: &Ast) -> Self {
        let mut doubles = HashSet::new();
        collect(body, &mut doubles);
        Self(doubles)
    }

    /// The double slots of `forms`, the top-level forms of the program entry.
    pub(crate) fn of_forms(forms: &[Ast]) -> Self {
        let mut doubles = HashSet::new();
        forms.iter().for_each(|form| collect(form, &mut doubles));
        Self(doubles)
    }

    /// Whether `ast` is statically a double: a double literal, a double
    /// local, or `+`, `-`, `*`, `/`, `inc` or `dec` with such an operand,
    /// whose result is always a double.
    pub(crate) fn contains(&self, ast: &Ast) -> bool {
        is_double(ast, &self.0)
    }
}

/// Whether `ast` is a double when the locals of `doubles` are.
fn is_double(ast: &Ast, doubles: &HashSet<u32>) -> bool {
    match ast {
        Ast::Float(_) => true,
        Ast::Local(slot) => doubles.contains(slot),
        Ast::Call {
            callee: Callee::Prim(prim),
            args,
            ..
        } => DOUBLE_ARITHMETIC.contains(prim) && args.iter().any(|arg| is_double(arg, doubles)),
        _ => false,
    }
}

/// Adds to `doubles` the double slots that `ast` binds, outside the bodies
/// of its lambdas.
fn collect(ast: &Ast, doubles: &mut HashSet<u32>) {
    match ast {
        Ast::Let { slots, body } => {
            for (slot, init) in slots {
                collect(init, doubles);
                if is_double(init, doubles) {
                    doubles.insert(*slot);
                }
            }
            collect(body, doubles);
        }
        Ast::Loop { slots, body } => collect_loop(slots, body, doubles),
        other => for_each_child(other, &mut |child| collect(child, doubles)),
    }
}

/// Adds to `doubles` the double slots of the loop of `slots` and `body`: the
/// slots whose initializer and every `recur` argument are doubles, and the
/// double slots bound inside `body` under that assumption.
///
/// Each round assumes the remaining candidates and drops those a `recur`
/// passes a value that is not a double; the candidates only shrink, so it
/// ends after at most one round per slot.
fn collect_loop(slots: &[(u32, Ast)], body: &Ast, doubles: &mut HashSet<u32>) {
    for (_, init) in slots {
        collect(init, doubles);
    }
    let mut candidates: Vec<bool> = slots
        .iter()
        .map(|(_, init)| is_double(init, doubles))
        .collect();
    loop {
        let mut assumed = doubles.clone();
        let chosen = slots.iter().zip(&candidates).filter(|(_, &double)| double);
        assumed.extend(chosen.map(|((slot, _), _)| *slot));
        collect(body, &mut assumed);
        let mut kept = candidates.clone();
        keep_recur_doubles(body, &assumed, &mut kept);
        if kept == candidates {
            *doubles = assumed;
            return;
        }
        candidates = kept;
    }
}

/// Clears each entry of `kept` whose position a `recur` of the current loop
/// in `ast` passes a value that is not a double under `doubles`.
///
/// `recur` occurs only in tail position, so the walk follows the branches of
/// `if`, the bodies of `let` and the forms of `do`; a nested loop owns its
/// recurs.
fn keep_recur_doubles(ast: &Ast, doubles: &HashSet<u32>, kept: &mut [bool]) {
    match ast {
        Ast::Recur(args) => {
            for (double, arg) in kept.iter_mut().zip(args) {
                *double = *double && is_double(arg, doubles);
            }
        }
        Ast::If(_, then, otherwise) => {
            keep_recur_doubles(then, doubles, kept);
            keep_recur_doubles(otherwise, doubles, kept);
        }
        Ast::Let { body, .. } => keep_recur_doubles(body, doubles, kept),
        Ast::Do(forms) => forms
            .iter()
            .for_each(|form| keep_recur_doubles(form, doubles, kept)),
        _ => {}
    }
}

#[cfg(test)]
#[path = "../tests/unit/static_double/mod.rs"]
mod tests;

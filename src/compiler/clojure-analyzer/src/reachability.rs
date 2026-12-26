//! Removal of the functions no program path reaches, before code generation
//! (#662).
//!
//! Every build analyzes the whole compiled core, but a program reaches only
//! part of it. A function is reachable when the main body names it, or a
//! reachable function does, through a direct call ([`Callee::Fn`]), a
//! function value ([`Ast::FnRef`]) or a closure ([`Ast::MakeFn`]). The main
//! body is kept whole, so every global initializer and every protocol and
//! multimethod registration ([`Ast::RegisterMethod`], [`Ast::RegisterMulti`])
//! is a root.
//!
//! INVARIANT: functions are called only through these three references.
//! Generated code declares every function with local linkage and never looks
//! one up by name, so a function that none of them reaches cannot run.
//! Dynamic lookups are references too: `(var f)` and the namespace table
//! behind `resolve` and `ns-resolve` hold a getter closure that names each
//! mapped function, so a program that reflects keeps every mapped function.

use crate::ast::{Ast, Callee, Function, Program};
use std::collections::{HashMap, HashSet};

/// Removes from `program` every function its main body does not reach,
/// keeping the others in their order. Returns how many were removed.
pub fn prune_unreachable_functions(program: &mut Program) -> usize {
    let reached = reachable_names(program);
    let before = program.functions.len();
    program
        .functions
        .retain(|function| reached.contains(function.name.as_str()));
    before - program.functions.len()
}

/// The names of the functions reachable from the main body of `program`.
fn reachable_names(program: &Program) -> HashSet<String> {
    let by_name: HashMap<&str, &Function> = program
        .functions
        .iter()
        .map(|function| (function.name.as_str(), function))
        .collect();
    let mut pending = Vec::new();
    program
        .main_body
        .iter()
        .for_each(|ast| referenced_functions(ast, &mut pending));
    let mut reached = HashSet::new();
    while let Some(name) = pending.pop() {
        let Some(function) = by_name.get(name.as_str()) else {
            continue;
        };
        if !reached.insert(name) {
            continue;
        }
        for method in &function.methods {
            referenced_functions(&method.body, &mut pending);
        }
    }
    reached
}

/// Appends to `out` the name of every function that `ast` references.
///
/// The match lists every [`Ast`] variant, so a new variant does not compile
/// until it states its references.
fn referenced_functions(ast: &Ast, out: &mut Vec<String>) {
    match ast {
        Ast::Int(_)
        | Ast::Float(_)
        | Ast::Bool(_)
        | Ast::Nil
        | Ast::Str(_)
        | Ast::Keyword(_)
        | Ast::Symbol(_)
        | Ast::GlobalRef(_)
        | Ast::Local(_)
        | Ast::Capture(_) => {}
        Ast::FnRef(name) => out.push(name.clone()),
        Ast::MakeFn {
            lambda, captures, ..
        } => {
            out.push(lambda.clone());
            each(captures, out);
        }
        Ast::Call { callee, args, .. } => {
            if let Callee::Fn(name) = callee {
                out.push(name.clone());
            }
            each(args, out);
        }
        Ast::VecLit(items) | Ast::SetLit(items) | Ast::Do(items) | Ast::Recur(items) => {
            each(items, out)
        }
        Ast::MapLit(pairs) => pairs.iter().for_each(|(key, value)| {
            referenced_functions(key, out);
            referenced_functions(value, out);
        }),
        Ast::DefGlobal { value, .. } => referenced_functions(value, out),
        Ast::If(test, then, otherwise) => {
            for branch in [test, then, otherwise] {
                referenced_functions(branch, out);
            }
        }
        Ast::Let { slots, body } | Ast::Loop { slots, body } => {
            slots
                .iter()
                .for_each(|(_, init)| referenced_functions(init, out));
            referenced_functions(body, out);
        }
        Ast::CallValue { f, args, .. } => {
            referenced_functions(f, out);
            each(args, out);
        }
        Ast::Apply { f, fixed, coll, .. } => {
            referenced_functions(f, out);
            each(fixed, out);
            referenced_functions(coll, out);
        }
        Ast::MakeRecord { fields, .. } => fields
            .iter()
            .for_each(|(_, value)| referenced_functions(value, out)),
        Ast::RegisterMethod { key, impl_fn, .. } => {
            referenced_functions(key, out);
            referenced_functions(impl_fn, out);
        }
        Ast::RegisterMulti { dispatch_fn, .. } => referenced_functions(dispatch_fn, out),
    }
}

/// Appends the function references of each of `items` to `out`.
fn each(items: &[Ast], out: &mut Vec<String>) {
    items
        .iter()
        .for_each(|item| referenced_functions(item, out));
}

#[cfg(test)]
#[path = "../tests/unit/reachability/mod.rs"]
mod tests;

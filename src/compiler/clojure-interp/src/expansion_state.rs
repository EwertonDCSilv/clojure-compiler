//! Metadata, atoms, dynamic binding and checks for build-time macros (ADR-0028
//! G14, #994).
//!
//! Macros that compute while they expand use these: `with-meta`, `meta` (with
//! `vary-meta` in the bootstrap core), `atom`, `deref`, `reset!` (with
//! `swap!`), `*clojure-version*`, and the special forms `binding`, `resolve`
//! and `assert`, which need the interpreter's globals, as the reflective forms
//! of the `reflection` submodule (`eval`, `macroexpand`, `ns-resolve`,
//! `instance?`) do. Natives see plain values: [`call_native`] strips the
//! metadata of their arguments unless the native reads or keeps it.

use crate::{Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{pr_str, print_str, unmeta_all, NativeFn, Scope, Value};
use std::cell::RefCell;
use std::rc::Rc;

mod reflection;
pub(crate) use reflection::reflective;

/// Calls native `native` on `args`, without their metadata unless it keeps it.
///
/// # Errors
///
/// Returns the native's user-facing failure message.
pub(crate) fn call_native(native: &NativeFn, args: &[Value]) -> Result<Value, String> {
    match unmeta_all(args).filter(|_| !native.keeps_meta) {
        Some(plain) => (native.f)(&plain),
        None => (native.f)(args),
    }
}

/// Installs the metadata and atom natives and `*clojure-version*` into `it`.
pub(crate) fn install(it: &mut Interp) {
    keeping_meta(it, "with-meta", |a| {
        let [value, meta] = arity::<2>("with-meta", a)?;
        value.with_meta(meta.clone())
    });
    keeping_meta(it, "meta", |a| Ok(arity::<1>("meta", a)?[0].meta()));
    keeping_meta(it, "atom", |a| {
        let [value] = arity::<1>("atom", a)?;
        Ok(Value::Atom(Rc::new(RefCell::new(value.clone()))))
    });
    keeping_meta(it, "reset!", |a| {
        let [cell, value] = arity::<2>("reset!", a)?;
        *atom_cell("reset!", cell)?.borrow_mut() = value.clone();
        Ok(value.clone())
    });
    it.define(
        "deref",
        Value::Native(NativeFn::new("deref", |a| {
            let [cell] = arity::<1>("deref", a)?;
            Ok(atom_cell("deref", cell)?.borrow().clone())
        })),
    );
    it.define("*clojure-version*", clojure_version());
}

/// Defines native `name`, which receives its arguments with their metadata.
fn keeping_meta(
    it: &mut Interp,
    name: &'static str,
    f: impl Fn(&[Value]) -> Result<Value, String> + 'static,
) {
    it.define(name, Value::Native(NativeFn::keeping_meta(name, f)));
}

/// The `N` arguments of `name`, or an arity error.
fn arity<'a, const N: usize>(name: &str, args: &'a [Value]) -> Result<&'a [Value; N], String> {
    args.try_into()
        .map_err(|_| format!("{name} requer {N} argumento(s), recebeu {}", args.len()))
}

/// The cell of atom `value`, or an error naming `name`.
fn atom_cell<'a>(name: &str, value: &'a Value) -> Result<&'a RefCell<Value>, String> {
    match value.unmeta() {
        Value::Atom(cell) => Ok(cell),
        other => Err(format!(
            "{name}: esperava atom, recebeu {}",
            other.type_name()
        )),
    }
}

/// `*clojure-version*` of the Clojure release the compiler targets, 1.12.5.
fn clojure_version() -> Value {
    let entry = |key: &str, value: Value| (Value::keyword(Name::simple(key)), value);
    Value::Map(Rc::new(vec![
        entry("major", Value::Int(1)),
        entry("minor", Value::Int(12)),
        entry("incremental", Value::Int(5)),
        entry("qualifier", Value::Nil),
    ]))
}

/// The `(name, value form)` pairs of a `binding` vector.
fn binding_pairs(args: &[SForm], span: Span) -> Result<Vec<(String, &SForm)>, Control> {
    let invalid = || {
        Control::from(EvalError::at(
            "binding requer vetor de pares símbolo/valor",
            span,
        ))
    };
    let Some(Form::Vector(items)) = args.first().map(|f| f.node.strip_meta()) else {
        return Err(invalid());
    };
    if items.len() % 2 != 0 {
        return Err(invalid());
    }
    items
        .chunks(2)
        .map(|pair| match pair[0].node.strip_meta() {
            Form::Symbol(n) => Ok((n.name.clone(), &pair[1])),
            _ => Err(invalid()),
        })
        .collect()
}

impl Interp {
    /// `(binding [var value ...] body...)`: evaluates every value, rebinds each
    /// existing global for the body and restores the previous values afterwards,
    /// also when the body fails. The bootstrap is single-threaded, so the new
    /// values are visible to every function the body calls.
    pub(crate) fn sf_binding(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let mut values = Vec::new();
        for (name, form) in binding_pairs(args, span)? {
            if !self.globals.contains_key(&name) {
                let message = format!("binding: var não encontrada: {name}");
                return Err(EvalError::at(message, span).into());
            }
            values.push((name, self.eval(form, env)?));
        }
        let saved: Vec<(String, Option<Value>)> = values
            .into_iter()
            .map(|(name, value)| (name.clone(), self.globals.insert(name, value)))
            .collect();
        let depth = self.bound_vars.len();
        self.bound_vars
            .extend(saved.iter().map(|(name, _)| name.clone()));
        let result = self.sf_do(&args[1..], env);
        self.bound_vars.truncate(depth);
        for (name, previous) in saved.into_iter().rev() {
            if let Some(value) = previous {
                self.globals.insert(name, value);
            }
        }
        result
    }

    /// `(resolve sym)`: the global `sym` names, or nil. The bootstrap has no Var
    /// objects, so the result is the global's value, as `(var x)` gives; a global
    /// whose value is nil or false resolves to that falsy value.
    pub(crate) fn sf_resolve(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [form] = args else {
            return Err(EvalError::at("resolve requer 1 argumento", span).into());
        };
        let Value::Symbol(name) = self.eval(form, env)?.unmeta().clone() else {
            return Err(EvalError::at("resolve requer um símbolo", span).into());
        };
        let global = self
            .qualified_global(&name)
            .or_else(|| self.globals.get(&name.name));
        Ok(global.cloned().unwrap_or(Value::Nil))
    }

    /// `(assert test message?)`: nil when `test` is truthy; otherwise fails with
    /// the JVM's AssertionError text, `Assert failed: message` and the test form.
    pub(crate) fn sf_assert(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let (test, message) = match args {
            [test] => (test, None),
            [test, message] => (test, Some(message)),
            _ => return Err(EvalError::at("assert requer teste e mensagem opcional", span).into()),
        };
        if self.eval(test, env)?.is_truthy() {
            return Ok(Value::Nil);
        }
        let form = pr_str(&crate::form_to_value(test));
        let text = match message {
            Some(message) => format!("{}\n{form}", print_str(&self.eval(message, env)?)),
            None => form,
        };
        Err(EvalError::at(format!("Assert failed: {text}"), span).into())
    }
}

#[cfg(test)]
#[path = "../tests/unit/expansion_state/mod.rs"]
mod tests;

//! Metadata, atoms and checks for build-time macros (ADR-0028 G14, #994).
//!
//! Macros that compute while they expand use these: `with-meta`, `meta` (with
//! `vary-meta` in the bootstrap core), `atom`, `deref`, `reset!` (with
//! `swap!`), `*clojure-version*`, and the special form `resolve`, which
//! needs the interpreter's state, as the reflective forms
//! of the `reflection` submodule (`eval`, `macroexpand`, `ns-resolve`,
//! `instance?`) do. Natives see plain values: [`call_native`] strips the
//! metadata of their arguments unless the native reads or keeps it.

use crate::{EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{unmeta_all, NativeFn, Scope, Value};
use std::rc::Rc;

mod reflection;
pub(crate) use reflection::{class_name, reflective};

/// The natives whose result keeps the metadata of their collection
/// argument, as on the JVM (#1196). `update` and `into` keep it through
/// `assoc` and `conj`, and the core's `pop` copies it.
const KEEPS_COLLECTION_META: [&str; 5] = ["conj", "assoc", "dissoc", "disj", "empty"];

/// Calls native `native` on `args`, without their metadata unless it keeps
/// it. A native of [`KEEPS_COLLECTION_META`] gives its result the metadata of
/// its first argument, and its record type while the result holds every
/// declared field (#1267).
///
/// # Errors
///
/// Returns the native's user-facing failure message.
pub(crate) fn call_native(native: &NativeFn, args: &[Value]) -> Result<Value, String> {
    let result = match unmeta_all(args).filter(|_| !native.keeps_meta) {
        Some(plain) => (native.f)(&plain),
        None => (native.f)(args),
    }?;
    match args.first() {
        Some(first) => keep_collection_meta(&native.name, first, result),
        None => Ok(result),
    }
}

/// `result` of native `name` with the metadata of `first`, its collection
/// argument, when `name` is one of [`KEEPS_COLLECTION_META`]; unchanged
/// otherwise.
///
/// # Errors
///
/// Returns the failure to annotate `result`.
pub(crate) fn keep_collection_meta(
    name: &str,
    first: &Value,
    result: Value,
) -> Result<Value, String> {
    match first {
        Value::Meta(annotated) if KEEPS_COLLECTION_META.contains(&name) => {
            annotated.annotate(result)
        }
        _ => Ok(result),
    }
}

/// Installs the metadata natives and `*clojure-version*` into `it`.
pub(crate) fn install(it: &mut Interp) {
    reflection::install_type_natives(it);
    keeping_meta(it, "with-meta", |a| {
        let [value, meta] = arity::<2>("with-meta", a)?;
        value.with_meta(meta.clone())
    });
    keeping_meta(it, "meta", |a| Ok(arity::<1>("meta", a)?[0].meta()));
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

/// The entries of metadata map `base` with those of `added`, a key of
/// `added` replacing the same key of `base`.
fn merged_meta(base: &Value, added: &Value) -> Value {
    let entries = |map: &Value| match map.unmeta() {
        Value::Map(entries) => entries.to_vec(),
        _ => Vec::new(),
    };
    let added = entries(added);
    let mut merged: Vec<(Value, Value)> = entries(base)
        .into_iter()
        .filter(|(key, _)| !added.iter().any(|(k, _)| k == key))
        .collect();
    merged.extend(added);
    Value::Map(clojure_value::PMap::from_pairs(merged))
}

/// `*clojure-version*` of the Clojure release the compiler targets, 1.12.5.
fn clojure_version() -> Value {
    let entry = |key: &str, value: Value| (Value::keyword(Name::simple(key)), value);
    Value::Map(clojure_value::PMap::from_pairs(vec![
        entry("major", Value::Int(1)),
        entry("minor", Value::Int(12)),
        entry("incremental", Value::Int(5)),
        entry("qualifier", Value::Nil),
    ]))
}

impl Interp {
    /// Evaluates `form` written with reader metadata `meta`. A vector, map
    /// or set literal receives the metadata, merged into any it already has,
    /// with a written `^{...}` map evaluated as the JVM compiler does, so
    /// `^{:tag t} [1]` holds the value of `t`; `^:k` and `^Tag` are data. The
    /// metadata of any other form is not part of its value (#1196).
    pub(crate) fn eval_annotated(
        &mut self,
        meta: &SForm,
        form: &SForm,
        env: &Option<Rc<Scope>>,
    ) -> E {
        let value = self.eval(form, env)?;
        let literal = matches!(
            form.node.strip_meta(),
            Form::Vector(_) | Form::Map(_) | Form::Set(_)
        );
        if !literal {
            return Ok(value);
        }
        let added = match meta.node.strip_meta() {
            Form::Map(_) => self.eval(meta, env)?,
            _ => crate::to_form::reader_meta(meta),
        };
        let merged = merged_meta(&value.meta(), &added);
        value
            .with_meta(merged)
            .map_err(|msg| EvalError::at(msg, meta.span).into())
    }

    /// `(alter-meta! ref f & args)`: makes `(apply f meta args)` the
    /// metadata of atom or Var `ref`, and returns it.
    pub(crate) fn sf_alter_meta(
        &mut self,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let [reference, function, rest @ ..] = args else {
            return Err(EvalError::at("alter-meta! requer referência e função", span).into());
        };
        let reference = self.eval(reference, env)?;
        let function = self.eval(function, env)?;
        let current = crate::references::meta_cell("alter-meta!", &reference)
            .map_err(|msg| EvalError::at(msg, span))?
            .borrow()
            .clone();
        let mut call_args = vec![current];
        for arg in rest {
            call_args.push(self.eval(arg, env)?);
        }
        let meta = self.invoke(&function, call_args, Some(span))?;
        if let Ok(cell) = crate::references::meta_cell("alter-meta!", &reference) {
            *cell.borrow_mut() = meta.clone();
        }
        Ok(meta)
    }

    /// `(resolve sym)`: the Var `sym` names in the current namespace, else
    /// the class value it names ([`Interp::class_named`], #1258), or nil
    /// (see [`crate::vars`]). A function only the compiled core defines is
    /// loaded first, so its Var holds the function (#1355); without the
    /// compiled definitions it resolves to an unbound Var (see
    /// [`Interp::declare_compiled_core`]).
    /// `(resolve locals sym)` is nil when the map `locals`, such as `&env`,
    /// has `sym` as a key, as on the JVM (#1264).
    pub(crate) fn sf_resolve(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let (locals, form) = match args {
            [form] => (None, form),
            [locals, form] => (Some(self.eval(locals, env)?), form),
            _ => return Err(EvalError::at("resolve requer 1 ou 2 argumentos", span).into()),
        };
        let symbol = self.eval(form, env)?;
        let Value::Symbol(name) = symbol.unmeta().clone() else {
            return Err(EvalError::at("resolve requer um símbolo", span).into());
        };
        if locals.is_some_and(|locals| crate::primitives::contains(&locals, &symbol)) {
            return Ok(Value::Nil);
        }
        self.load_on_demand(&name)?;
        let var = self.resolve_var(&name).map(Value::Var);
        Ok(var
            .or_else(|| self.class_named(&name))
            .unwrap_or(Value::Nil))
    }
}

#[cfg(test)]
#[path = "../tests/unit/expansion_state/mod.rs"]
mod tests;

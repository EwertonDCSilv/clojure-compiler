//! Atoms, volatiles, delays, futures and promises of the bootstrap interpreter (#994,
//! #1196, #1237).
//!
//! The natives here hold the state; the bootstrap core (`core.clj`) builds
//! on them the functions that must call a function, which a native cannot:
//! `deref` and `force` run a delay's thunk once through `__delay-thunk` and
//! `__realize!`; `reset!`, `swap!`, `swap-vals!`, `reset-vals!` and
//! `compare-and-set!` set the value with `__reset!` or
//! `__compare-and-set!` and then call each watch of `__watches` with the key,
//! the atom, the old and the new value, as the JVM does after every
//! successful change, even to an equal value; `future-call` calls its
//! function in the calling thread, as ADR-0030 AD8 allows, and wraps the
//! value with `__future`, so a future is realized when it is created; a
//! body that throws gives `__failed-future` of a thunk that throws the
//! JVM's `ExecutionException` at each `deref` (#1363).
//!
//! `compare-and-set!` compares the current value with `identical?`, as the
//! JVM compares references. An atom's metadata comes from `:meta` and is
//! replaced by `reset-meta!` and `alter-meta!`; `:validator` is not
//! supported. Only an atom has watches.

use crate::Interp;
use clojure_value::{AtomCell, CellKind, DelayCell, HostObject, NativeFn, PVec, Value};
use std::cell::RefCell;
use std::rc::Rc;

/// Installs the reference natives into `it`.
pub(crate) fn install(it: &mut Interp) {
    keeping_meta(it, "atom", new_atom);
    keeping_meta(it, "volatile!", |a| {
        let [value] = arity::<1>("volatile!", a)?;
        Ok(cell_value(CellKind::Volatile, value.clone()))
    });
    keeping_meta(it, "__reset!", |a| reset("reset!", CellKind::Atom, a));
    keeping_meta(it, "vreset!", |a| reset("vreset!", CellKind::Volatile, a));
    keeping_meta(it, "__compare-and-set!", compare_and_set);
    native(it, "reset-meta!", |a| {
        let [reference, meta] = arity::<2>("reset-meta!", a)?;
        *meta_cell("reset-meta!", reference)?.borrow_mut() = meta.clone();
        Ok(meta.clone())
    });
    native(it, "__deref", |a| {
        deref(arity::<1>("deref", a)?[0].unmeta())
    });
    install_kind_tests(it);
    install_watches(it);
    install_delays(it);
    install_promises(it);
}

/// Bootstrap promise class. Slot 0 is the delivered value and slot 1
/// distinguishes delivery of nil from an unfulfilled promise.
const PROMISE_CLASS: &str = "clojure.core.Promise";

/// The reference's promise object, if its class and slots represent a promise.
fn promise(value: &Value) -> Option<&HostObject> {
    match value.unmeta() {
        Value::Host(object) if object.class == PROMISE_CLASS => Some(object),
        _ => None,
    }
}

/// Installs promise creation, delivery and the timed deref predicate.
fn install_promises(it: &mut Interp) {
    native(it, "promise", |args| {
        arity::<0>("promise", args)?;
        Ok(Value::Host(Rc::new(HostObject::new(
            PROMISE_CLASS,
            vec![Value::Nil, Value::Bool(false)],
        ))))
    });
    native(it, "deliver", deliver);
    native(it, "__pending-promise?", |args| {
        let [value] = arity::<1>("__pending-promise?", args)?;
        Ok(Value::Bool(promise(value).is_some_and(|p| !delivered(p))))
    });
}

/// Whether delivery installed a value, including nil.
fn delivered(object: &HostObject) -> bool {
    matches!(object.slot(1), Some(Value::Bool(true)))
}

/// Installs the first delivery and returns the promise. Later deliveries return nil.
fn deliver(args: &[Value]) -> Result<Value, String> {
    let [reference, value] = arity::<2>("deliver", args)?;
    let object = promise(reference).ok_or_else(|| "deliver: esperava promise".to_string())?;
    if delivered(object) {
        return Ok(Value::Nil);
    }
    object.set_slot(0, value.clone());
    object.set_slot(1, Value::Bool(true));
    Ok(reference.clone())
}

/// Installs `volatile?`, `delay?`, `future?`, `realized?` and
/// `future-done?`.
fn install_kind_tests(it: &mut Interp) {
    native(it, "volatile?", |a| {
        let [value] = arity::<1>("volatile?", a)?;
        Ok(Value::Bool(
            matches!(value, Value::Atom(c) if c.kind == CellKind::Volatile),
        ))
    });
    native(it, "delay?", |a| {
        let [value] = arity::<1>("delay?", a)?;
        Ok(Value::Bool(matches!(value, Value::Delay(d) if !d.future)))
    });
    native(it, "future?", |a| {
        let [value] = arity::<1>("future?", a)?;
        Ok(Value::Bool(matches!(value, Value::Delay(d) if d.future)))
    });
    let realized = |a: &[Value]| match a {
        [Value::Delay(cell)] => Ok(Value::Bool(cell.is_realized())),
        [Value::Host(object)] if object.class == PROMISE_CLASS => {
            Ok(Value::Bool(delivered(object)))
        }
        [Value::LazySeq(lazy)] => Ok(Value::Bool(lazy.realized().is_some())),
        // The first cell of `iterate` holds its realized seed, as `Iterate` does.
        [Value::Cons(_)] => Ok(Value::Bool(true)),
        [other] => Err(format!(
            "realized? requer delay, future ou seq preguiçosa, recebeu {}",
            other.type_name()
        )),
        _ => Err(format!("realized? requer 1 argumento, recebeu {}", a.len())),
    };
    native(it, "realized?", realized);
    native(it, "future-done?", move |args| match args {
        [value] if promise(value).is_some() => Err("future-done?: esperava future".to_string()),
        _ => realized(args),
    });
}

/// Installs `add-watch`, `remove-watch` and `__watches`.
fn install_watches(it: &mut Interp) {
    native(it, "add-watch", |a| {
        let [atom, key, function] = arity::<3>("add-watch", a)?;
        let mut watches = atom_of("add-watch", atom)?.watches.borrow_mut();
        watches.retain(|(k, _)| k != key);
        watches.push((key.clone(), function.clone()));
        Ok(atom.clone())
    });
    native(it, "remove-watch", |a| {
        let [atom, key] = arity::<2>("remove-watch", a)?;
        atom_of("remove-watch", atom)?
            .watches
            .borrow_mut()
            .retain(|(k, _)| k != key);
        Ok(atom.clone())
    });
    native(it, "__watches", |a| {
        let [atom] = arity::<1>("__watches", a)?;
        let watches = atom_of("__watches", atom)?.watches.borrow();
        let pairs = watches
            .iter()
            .map(|(key, function)| Value::Vector(PVec::from(vec![key.clone(), function.clone()])))
            .collect::<PVec>();
        Ok(Value::Vector(pairs))
    });
}

/// Installs `__cljn-delay`, `__future`, `__failed-future`, `__delay-thunk`
/// and `__realize!`.
fn install_delays(it: &mut Interp) {
    native(it, "__cljn-delay", |a| {
        let [thunk] = arity::<1>("delay", a)?;
        Ok(Value::Delay(Rc::new(DelayCell::delay(thunk.clone()))))
    });
    keeping_meta(it, "__future", |a| {
        let [value] = arity::<1>("future", a)?;
        Ok(Value::Delay(Rc::new(DelayCell::future(value.clone()))))
    });
    native(it, "__failed-future", |a| {
        let [thunk] = arity::<1>("__failed-future", a)?;
        Ok(Value::Delay(Rc::new(DelayCell::failed_future(
            thunk.clone(),
        ))))
    });
    native(it, "__delay-thunk", |a| match a {
        [Value::Delay(cell)] => Ok(cell.thunk.borrow().clone().unwrap_or(Value::Nil)),
        [_] => Ok(Value::Nil),
        _ => Err("__delay-thunk requer 1 argumento".to_string()),
    });
    keeping_meta(it, "__realize!", |a| match a {
        [Value::Delay(cell), value] => {
            cell.thunk.replace(None);
            *cell.value.borrow_mut() = Some(value.clone());
            Ok(value.clone())
        }
        _ => Err("__realize! requer delay e valor".to_string()),
    });
}

/// Defines native `name`, which receives its arguments without metadata.
fn native(
    it: &mut Interp,
    name: &'static str,
    f: impl Fn(&[Value]) -> Result<Value, String> + 'static,
) {
    it.define(name, Value::Native(NativeFn::new(name, f)));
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

/// A new cell of `kind` holding `value`, without metadata.
fn cell_value(kind: CellKind, value: Value) -> Value {
    Value::Atom(Rc::new(AtomCell::new(kind, value, Value::Nil)))
}

/// `(atom x & options)`: a new atom holding `x`, with the metadata of a
/// `:meta` option.
///
/// # Errors
///
/// Fails for a `:validator` option, which the bootstrap does not support,
/// and for an unknown or unpaired option.
fn new_atom(args: &[Value]) -> Result<Value, String> {
    let Some((value, options)) = args.split_first() else {
        return Err("atom requer um valor".to_string());
    };
    if options.len() % 2 != 0 {
        return Err("atom requer opções em pares".to_string());
    }
    let mut meta = Value::Nil;
    for option in options.chunks(2) {
        match &option[0] {
            Value::Keyword(key) if key.ns.is_none() && key.name == "meta" => {
                meta = option[1].clone()
            }
            other => {
                return Err(format!(
                    "atom: opção não suportada: {}",
                    clojure_value::pr_str(other)
                ))
            }
        }
    }
    Ok(Value::Atom(Rc::new(AtomCell::new(
        CellKind::Atom,
        value.clone(),
        meta,
    ))))
}

/// `(reset! a x)` or `(vreset! v x)`: stores `x` in the cell of `kind`.
fn reset(name: &str, kind: CellKind, args: &[Value]) -> Result<Value, String> {
    let [cell, value] = arity::<2>(name, args)?;
    *cell_of(name, kind, cell)?.value.borrow_mut() = value.clone();
    Ok(value.clone())
}

/// `(__compare-and-set! a old new)`: stores `new` when the value of atom
/// `a` is `identical?` to `old`, and tells whether it did.
fn compare_and_set(args: &[Value]) -> Result<Value, String> {
    let [atom, old, new] = arity::<3>("compare-and-set!", args)?;
    let cell = atom_of("compare-and-set!", atom)?;
    let same = crate::primitives::identical(&cell.value.borrow(), old);
    if same {
        *cell.value.borrow_mut() = new.clone();
    }
    Ok(Value::Bool(same))
}

/// The value `reference` holds now: a Var's, an atom's or volatile's, or a
/// realized delay's.
///
/// # Errors
///
/// Fails for an unbound Var, an unrealized delay and any other value.
fn deref(reference: &Value) -> Result<Value, String> {
    match reference {
        Value::Var(_) => crate::vars::var_value(reference),
        Value::Atom(cell) => Ok(cell.value.borrow().clone()),
        Value::Host(object) if object.class == PROMISE_CLASS => match delivered(object) {
            true => Ok(object.slot(0).unwrap_or(Value::Nil)),
            false => Err("deref: promise pendente na única thread do bootstrap".to_string()),
        },
        Value::Delay(cell) => cell
            .value
            .borrow()
            .clone()
            .ok_or_else(|| "deref: delay não realizado".to_string()),
        // The compiled core's `reduced` (#1199) wraps its value in slot 0.
        Value::Host(object)
            if matches!(
                object.class.as_str(),
                "clojure.lang.Reduced" | "clojure.lang.Agent"
            ) =>
        {
            object
                .slot(0)
                .ok_or_else(|| "deref: referência sem valor".to_string())
        }
        other => Err(format!(
            "deref: esperava referência, recebeu {}",
            other.type_name()
        )),
    }
}

/// The cell of `value` when it is of `kind`, or an error naming `name`.
fn cell_of<'a>(name: &str, kind: CellKind, value: &'a Value) -> Result<&'a AtomCell, String> {
    match value.unmeta() {
        Value::Atom(cell) if cell.kind == kind => Ok(cell),
        other => {
            let expected = if kind == CellKind::Atom {
                "atom"
            } else {
                "volatile"
            };
            Err(format!(
                "{name}: esperava {expected}, recebeu {}",
                other.type_name()
            ))
        }
    }
}

/// The atom `value`, or an error naming `name`.
fn atom_of<'a>(name: &str, value: &'a Value) -> Result<&'a AtomCell, String> {
    cell_of(name, CellKind::Atom, value)
}

/// The metadata cell of reference `value`, an atom or a Var, for
/// `reset-meta!` and `alter-meta!`.
///
/// # Errors
///
/// Fails for any other value, where the JVM throws `ClassCastException`.
pub(crate) fn meta_cell<'a>(name: &str, value: &'a Value) -> Result<&'a RefCell<Value>, String> {
    match value.unmeta() {
        Value::Atom(cell) if cell.kind == CellKind::Atom => Ok(&cell.meta),
        Value::Var(var) => Ok(&var.meta),
        other => Err(format!(
            "{name}: esperava referência, recebeu {}",
            other.type_name()
        )),
    }
}

#[cfg(test)]
#[path = "../tests/unit/references/mod.rs"]
mod tests;

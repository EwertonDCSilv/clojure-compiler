//! Lazy sequences of the bootstrap interpreter (#1198).
//!
//! `(lazy-seq body)` expands, through the shared engine, to
//! `(__cljn-lazy-new (fn [] body))`, which wraps the function in a
//! [`LazySeq`]. Realizing one calls interpreted code, which natives cannot
//! do, so the interpreter realizes lazy seqs at its single native call site,
//! [`Interp::call_native_lazily`], before the native runs:
//!
//! - `first`, `rest`, `next`, `seq`, `empty?` and `nth` of a lazy seq or a
//!   cons cell step through it in [`crate::lazy_steps`], realizing only the cells they reach,
//!   so they work on infinite seqs;
//! - natives that only store or inspect their arguments ([`KEEPS_LAZY`])
//!   receive them unrealized, so `cons`, `conj`, `vector`, `realized?` and
//!   the type predicates leave them pending, and the map and set
//!   constructors realize only their keys and items ([`compared_positions`]);
//! - printing and equality ([`REALIZES_NESTED`]) realize every lazy seq
//!   their arguments hold, at any depth;
//! - every other native receives a top-level lazy seq or cons cell fully
//!   realized as a list, which never ends for an infinite seq, as on the
//!   JVM for a function that consumes the whole seq.
//!
//! A lazy seq realizes its body once and keeps the seq it produced: `nil`
//! for an empty one, else a list or a cons cell. A body that throws keeps
//! its function for a later attempt, as `clojure.lang.LazySeq` does. The
//! seqs are not chunked, unlike the JVM's seqs over vectors and ranges, so a
//! body runs only for the cells a consumer reaches, as in compiled code
//! (ADR-0028 decision 5).

use crate::expansion_state::call_native;
use crate::to_form::value_to_form;
use crate::{Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::SForm;
use clojure_value::{LazySeq, List, NativeFn, PMap, PSet, PVec, Value};
use std::rc::Rc;

/// Natives that receive lazy seqs and cons cells unrealized.
const KEEPS_LAZY: &[&str] = &[
    "__cljn-lazy-new",
    "__cljn-lazy-non-empty",
    "__cljn-host-object",
    "__cljn-host-object?",
    "__cljn-host-object-class",
    "__cljn-host-object-slot",
    "__cljn-persistent-vector?",
    "__instance-of?",
    "__class-name",
    "realized?",
    "seq?",
    "coll?",
    "sequential?",
    "list?",
    "vector?",
    "map?",
    "set?",
    "nil?",
    "some?",
    "fn?",
    "identical?",
    "type",
    "class",
    "instance?",
    "meta",
    "with-meta",
    "vector",
    "list",
    "conj",
    "cons",
    "atom",
    "__reset!",
    "volatile!",
    "vreset!",
    "ex-info",
];

/// Natives that compare some of their arguments by equality, as map keys or
/// set items: the first such position and the distance to the next one.
/// Only those arguments are realized, so a lazy map value stays pending.
fn compared_positions(name: &str) -> Option<(usize, usize)> {
    match name {
        "hash-map" | "array-map" => Some((0, 2)),
        "assoc" => Some((1, 2)),
        "hash-set" => Some((0, 1)),
        _ => None,
    }
}

/// Natives that print or compare their arguments, which realize every lazy
/// seq the arguments hold.
const REALIZES_NESTED: &[&str] = &[
    "=",
    "not=",
    "hash",
    "str",
    "pr-str",
    "print-str",
    "prn-str",
    "println-str",
    "pr",
    "prn",
    "print",
    "println",
    "format",
    "printf",
];

/// Whether sequence operations on `v` require interpreter-managed realization.
pub(crate) fn is_lazy(v: &Value) -> bool {
    matches!(v.unmeta(), Value::LazySeq(_) | Value::Cons(_)) || fresh_seq_thunk(v).is_some()
}

/// The thunk of a fresh traversal of an eduction or iteration object.
fn fresh_seq_thunk(v: &Value) -> Option<Value> {
    match v.unmeta() {
        Value::Host(object) if object.class == "clojure.core.Eduction" => object.slot(2),
        Value::Host(object) if object.class == "clojure.core.Iteration" => object.slot(1),
        _ => None,
    }
}

/// Whether `v` holds a lazy seq, a cons cell or an eduction at any depth,
/// its metadata included: a macro may annotate a symbol with a syntax-quoted
/// form.
fn holds_lazy(v: &Value) -> bool {
    if let Value::Meta(annotated) = v {
        if holds_lazy(&annotated.meta) {
            return true;
        }
    }
    match v.unmeta() {
        Value::LazySeq(_) | Value::Cons(_) => true,
        Value::Host(object) => object.class == "clojure.core.Eduction",
        Value::List(items) => items.iter().any(holds_lazy),
        Value::Vector(items) => items.iter().any(holds_lazy),
        Value::Set(items) => items.iter().any(holds_lazy),
        Value::Map(pairs) => pairs.iter().any(|(k, v)| holds_lazy(k) || holds_lazy(v)),
        _ => false,
    }
}

/// Installs `__cljn-lazy-new`, which the shared `lazy-seq` expansion calls,
/// and `__cljn-lazy-non-empty`, the never-empty tail of `iterate` and
/// `repeat`.
pub(crate) fn install(it: &mut Interp) {
    constructor(it, "__cljn-lazy-new", LazySeq::new);
    constructor(it, "__cljn-lazy-non-empty", LazySeq::non_empty);
}

/// Defines the native `name`, which wraps its one argument with `make`.
fn constructor(it: &mut Interp, name: &'static str, make: fn(Value) -> Rc<LazySeq>) {
    let native = NativeFn::new(name, move |args| match args {
        [thunk] => Ok(Value::LazySeq(make(thunk.clone()))),
        _ => Err(format!("{name} requer 1 argumento")),
    });
    it.define(name, Value::Native(native));
}

impl Interp {
    /// Calls `native` with `args`, realizing lazy arguments as the module
    /// documentation describes.
    ///
    /// # Errors
    ///
    /// Returns the failure of a lazy body or of the native.
    pub(crate) fn call_native_lazily(
        &mut self,
        native: &Rc<NativeFn>,
        args: Vec<Value>,
        span: Option<Span>,
    ) -> E {
        if let Some(result) = self.reified_native(native, &args, span) {
            return result;
        }
        let name = native.name.as_str();
        if name == "re-find" {
            if let Some(result) = self.find_matcher(&args, span) {
                return result;
            }
        }
        if let Some(result) = self.namespace_query(name, &args, span) {
            return result;
        }
        if let Some(result) = self.sorted_native(name, &args, span) {
            return result;
        }
        if name == "count"
            && args
                .first()
                .is_some_and(|arg| fresh_seq_thunk(arg).is_some())
        {
            // The JVM's Eduction is not Counted (#885).
            let class = match args[0].unmeta() {
                Value::Host(object) => object.class.as_str(),
                _ => unreachable!("fresh sequence thunk requires a host object"),
            };
            let short = class.rsplit('.').next().unwrap_or(class);
            let msg = format!("count not supported on this type: {short}");
            return Err(EvalError { msg, span }.into());
        }
        let args = if REALIZES_NESTED.contains(&name) {
            self.realize_nested_args(args, span)?
        } else if !args.iter().any(is_lazy) || KEEPS_LAZY.contains(&name) {
            args
        } else if let Some((start, step)) = compared_positions(name) {
            self.realize_positions(args, start, step, span)?
        } else if let Some(result) = self.seq_step(name, &args, span) {
            return result;
        } else {
            self.realize_args(args, span)?
        };
        if let Some(result) = self.sorted_constructor(name, &args, span) {
            return result;
        }
        if let Some(printed) = self.print_with_methods(name, &args, span) {
            return printed;
        }
        match call_native(native, &args) {
            Ok(value) => Ok(value),
            Err(msg) => match self.host_member_fallback(name, &args, span) {
                Some(result) => result,
                None => Err(self.native_failure(name, &args, EvalError { msg, span })),
            },
        }
    }

    /// Realizes the body of `lazy` once and returns its seq: `nil`, a
    /// non-empty list or a cons cell.
    ///
    /// # Errors
    ///
    /// Returns the body's failure, which leaves the body to run again, or an
    /// error when the body's value is not seqable.
    fn force(&mut self, lazy: &LazySeq, span: Option<Span>) -> E {
        if let Some(seq) = lazy.realized() {
            return Ok(seq);
        }
        let Some(thunk) = lazy.take_thunk() else {
            let msg = "seq preguiçosa realizada dentro do próprio corpo".to_string();
            return Err(EvalError { msg, span }.into());
        };
        let produced = match self.invoke(&thunk, Vec::new(), span) {
            Ok(value) => value,
            Err(error) => {
                lazy.restore_thunk(thunk);
                return Err(error);
            }
        };
        let seq = self.seq_of(produced, span)?;
        lazy.set_realized(seq.clone());
        Ok(seq)
    }

    /// The seq of the value a lazy body produced: nested lazy seqs realized,
    /// an empty collection as `nil`, a non-empty list as itself, in O(1)
    /// (#1362), and another collection as a list of its items.
    fn seq_of(&mut self, produced: Value, span: Option<Span>) -> E {
        let value = self.head(produced, span)?;
        match &value {
            Value::Nil | Value::Cons(_) => return Ok(value),
            Value::List(list) if list.count() == 0 => return Ok(Value::Nil),
            Value::List(_) => return Ok(value),
            _ => {}
        }
        let items = crate::primitives::seq_or_err(&value).map_err(|msg| EvalError { msg, span })?;
        Ok(if items.is_empty() {
            Value::Nil
        } else {
            Value::List(List::from_vec(items))
        })
    }

    /// `v` with the lazy seqs at its head realized, so it is not a lazy seq.
    /// An eduction at the head yields a fresh seq, which nothing caches, so
    /// its transducers run again at every use (#885).
    ///
    /// # Errors
    ///
    /// Returns a failure from a lazy body or a fresh traversal.
    pub(crate) fn head(&mut self, v: Value, span: Option<Span>) -> E {
        let mut current = v;
        loop {
            current = match current.unmeta() {
                Value::LazySeq(lazy) => {
                    let lazy = Rc::clone(lazy);
                    self.force(&lazy, span)?
                }
                _ => match fresh_seq_thunk(&current) {
                    Some(thunk) => self.invoke(&thunk, Vec::new(), span)?,
                    None => return Ok(current),
                },
            };
        }
    }

    /// `v` as a list of all its items when it is a lazy seq or a cons cell;
    /// any other value unchanged.
    ///
    /// # Errors
    ///
    /// Returns the failure of a lazy body, or an error for a tail that is
    /// not seqable.
    pub(crate) fn realize(&mut self, v: Value, span: Option<Span>) -> E {
        if !is_lazy(&v) {
            return Ok(v);
        }
        let mut items = Vec::new();
        let mut current = v;
        loop {
            current = self.head(current, span)?;
            let Value::Cons(cell) = current.unmeta() else {
                break;
            };
            items.push(cell.first.clone());
            current = cell.rest.clone();
        }
        let tail =
            crate::primitives::seq_or_err(&current).map_err(|msg| EvalError { msg, span })?;
        items.extend(tail);
        Ok(Value::List(List::from_vec(items)))
    }

    /// `v` with every lazy seq it holds realized, at any depth.
    ///
    /// # Errors
    ///
    /// Returns the failure of a lazy body.
    pub(crate) fn realize_nested(
        &mut self,
        v: &Value,
        span: Option<Span>,
    ) -> Result<Value, Control> {
        if !holds_lazy(v) {
            return Ok(v.clone());
        }
        let realized = self.realize(v.unmeta().clone(), span)?;
        let deep = |it: &mut Self, items: Vec<Value>| -> Result<Vec<Value>, Control> {
            items
                .iter()
                .map(|item| it.realize_nested(item, span))
                .collect()
        };
        let value = match &realized {
            Value::List(list) => {
                Value::List(List::from_vec(deep(self, list.iter().cloned().collect())?))
            }
            Value::Vector(items) => Value::Vector(PVec::from(deep(self, items.to_vec())?)),
            Value::Set(items) => Value::Set(PSet::from(deep(self, items.to_vec())?)),
            Value::Map(pairs) => Value::Map(self.realize_pairs(pairs, span)?),
            other => other.clone(),
        };
        match v {
            Value::Meta(annotated) => {
                let meta = self.realize_nested(&annotated.meta, span)?;
                value
                    .with_meta(meta)
                    .map_err(|msg| EvalError { msg, span }.into())
            }
            _ => Ok(value),
        }
    }

    /// `value` with every lazy seq it holds realized, for a caller that
    /// prints it or converts it to a form.
    ///
    /// # Errors
    ///
    /// Returns the failure of a lazy body.
    pub fn realize_value(&mut self, value: &Value) -> Result<Value, EvalError> {
        self.realize_nested(value, None)
            .map_err(|c| c.into_error(|| EvalError::new("recur inválido")))
    }

    /// The form `value` represents as data, with its lazy seqs realized first,
    /// as a macro's expansion built by syntax-quote holds them (#1199).
    ///
    /// # Errors
    ///
    /// Returns the failure of a lazy body, or the error of a value that has no
    /// form.
    pub(crate) fn form_of(&mut self, value: &Value, span: Span) -> Result<SForm, Control> {
        let value = self.realize_nested(value, Some(span))?;
        value_to_form(&value, span).map_err(|msg| EvalError::at(msg, span).into())
    }

    /// The entries of a map with every lazy seq they hold realized.
    ///
    /// A hash map stays hashed and an array map keeps its order.
    fn realize_pairs(&mut self, pairs: &PMap, span: Option<Span>) -> Result<PMap, Control> {
        let realized = pairs
            .iter()
            .map(|(k, v)| Ok((self.realize_nested(k, span)?, self.realize_nested(v, span)?)))
            .collect::<Result<Vec<_>, Control>>()?;
        Ok(match pairs.is_hashed() {
            true => PMap::hashed(realized),
            false => PMap::array(realized),
        })
    }

    /// `args` with each top-level lazy seq or cons cell realized as a list.
    fn realize_args(
        &mut self,
        args: Vec<Value>,
        span: Option<Span>,
    ) -> Result<Vec<Value>, Control> {
        args.into_iter()
            .map(|arg| self.realize(arg, span))
            .collect()
    }

    /// `args` with the lazy seqs at positions `start`, `start + step`, ...
    /// realized as lists.
    fn realize_positions(
        &mut self,
        args: Vec<Value>,
        start: usize,
        step: usize,
        span: Option<Span>,
    ) -> Result<Vec<Value>, Control> {
        let compared = |i: usize| i >= start && (i - start).is_multiple_of(step);
        args.into_iter()
            .enumerate()
            .map(|(i, arg)| {
                if compared(i) {
                    self.realize(arg, span)
                } else {
                    Ok(arg)
                }
            })
            .collect()
    }

    /// `args` with every lazy seq they hold realized.
    fn realize_nested_args(
        &mut self,
        args: Vec<Value>,
        span: Option<Span>,
    ) -> Result<Vec<Value>, Control> {
        if !args.iter().any(holds_lazy) {
            return Ok(args);
        }
        args.iter()
            .map(|arg| self.realize_nested(arg, span))
            .collect()
    }
}

#[cfg(test)]
#[path = "../tests/unit/lazy/mod.rs"]
mod tests;

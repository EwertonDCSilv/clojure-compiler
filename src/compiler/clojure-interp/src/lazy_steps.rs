//! The seq functions of lazy seqs and cons cells in the bootstrap
//! interpreter (#1198).
//!
//! [`Interp::seq_step`] computes `first`, `rest`, `next`, `seq`, `empty?`
//! and `nth` of a lazy seq or a cons cell by realizing only the cells they
//! reach, so they work on infinite seqs, then hands a realized list or
//! collection back to the native function of the same name. A lazy seq
//! known to be non-empty, the tail of `iterate` or `repeat`, stays
//! unrealized under `seq` and `next`, as `clojure.lang.Iterate` does.

use crate::lazy::is_lazy;
use crate::{EvalError, Interp, E};
use clojure_span::Span;
use clojure_value::{List, Value};

/// The lazy seq `v` when it is unrealized and known to be non-empty.
fn pending_non_empty(v: &Value) -> Option<&Value> {
    match v.unmeta() {
        Value::LazySeq(lazy) if lazy.is_non_empty() && lazy.realized().is_none() => Some(v),
        _ => None,
    }
}

impl Interp {
    /// The result of the seq function `name` on `args`, whose first is a
    /// lazy seq or a cons cell, computed by realizing only the cells it
    /// reaches; `None` for another function.
    pub(crate) fn seq_step(&mut self, name: &str, args: &[Value], span: Option<Span>) -> Option<E> {
        let [coll, rest @ ..] = args else { return None };
        if !is_lazy(coll) {
            return None;
        }
        let coll = coll.clone();
        match (name, rest) {
            ("first", []) => Some(self.step_first(coll, span)),
            ("rest", []) => Some(self.step_rest(coll, span)),
            ("next", []) => Some(self.step_next(coll, span)),
            ("seq", []) => Some(self.step_seq(coll, span)),
            ("empty?", []) => Some(
                self.step_seq(coll, span)
                    .map(|s| Value::Bool(matches!(s, Value::Nil))),
            ),
            ("nth", [index, default @ ..]) if default.len() <= 1 => {
                Some(self.step_nth(coll, index, default.first(), span))
            }
            _ => None,
        }
    }

    /// `(first coll)` of a lazy seq or cons cell.
    fn step_first(&mut self, coll: Value, span: Option<Span>) -> E {
        match self.first_cell(coll, span)? {
            Value::Cons(cell) => Ok(cell.first.clone()),
            other => self.call_named("first", other, span),
        }
    }

    /// `(rest coll)`: the tail of the first cell, left unrealized.
    fn step_rest(&mut self, coll: Value, span: Option<Span>) -> E {
        match self.first_cell(coll, span)? {
            Value::Cons(cell) => Ok(cell.rest.clone()),
            Value::Nil => Ok(Value::List(List::empty())),
            other => self.call_named("rest", other, span),
        }
    }

    /// `(next coll)`: the seq of the tail, `nil` when it is empty; a tail
    /// known to be non-empty stays unrealized, as `Iterate.next` does.
    fn step_next(&mut self, coll: Value, span: Option<Span>) -> E {
        let tail = self.step_rest(coll, span)?;
        if let Some(pending) = pending_non_empty(&tail) {
            return Ok(pending.clone());
        }
        match self.head(tail, span)? {
            Value::Cons(cell) => Ok(Value::Cons(cell)),
            other => self.call_named("seq", other, span),
        }
    }

    /// `(seq coll)`: `nil` for an empty seq, else the realized first cell,
    /// or the unrealized seq itself when it is known to be non-empty.
    fn step_seq(&mut self, coll: Value, span: Option<Span>) -> E {
        if let Some(pending) = pending_non_empty(&coll) {
            return Ok(pending.clone());
        }
        self.first_cell(coll, span)
    }

    /// The seq of `coll` with its first cell realized: `nil`, a cons cell
    /// or the seq of a collection.
    fn first_cell(&mut self, coll: Value, span: Option<Span>) -> E {
        match self.head(coll, span)? {
            Value::Cons(cell) => Ok(Value::Cons(cell)),
            other => self.call_named("seq", other, span),
        }
    }

    /// `(nth coll index default?)`, walking the cells up to `index`.
    fn step_nth(
        &mut self,
        coll: Value,
        index: &Value,
        default: Option<&Value>,
        span: Option<Span>,
    ) -> E {
        let Value::Int(mut remaining) = index else {
            return Err(EvalError {
                msg: "nth: índice deve ser inteiro".into(),
                span,
            }
            .into());
        };
        let mut current = coll;
        loop {
            current = self.head(current, span)?;
            let Value::Cons(cell) = current.unmeta() else {
                break;
            };
            if remaining == 0 {
                return Ok(cell.first.clone());
            }
            remaining -= 1;
            current = cell.rest.clone();
        }
        let mut args = vec![current, Value::Int(remaining)];
        args.extend(default.cloned());
        self.call_global("nth", args, span)
    }

    /// Calls the global function `name` with the single argument `arg`.
    fn call_named(&mut self, name: &str, arg: Value, span: Option<Span>) -> E {
        self.call_global(name, vec![arg], span)
    }

    /// Calls the global function `name` with `args`.
    fn call_global(&mut self, name: &str, args: Vec<Value>, span: Option<Span>) -> E {
        let qualified = self.globals.get(&format!("clojure.core/{name}"));
        let Some(function) = qualified.or_else(|| self.globals.get(name)).cloned() else {
            let msg = format!("símbolo não resolvido: {name}");
            return Err(EvalError { msg, span }.into());
        };
        self.invoke(&function, args, span)
    }
}

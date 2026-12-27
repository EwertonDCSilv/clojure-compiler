//! Thread bindings of Vars in the bootstrap interpreter (#1195).
//!
//! `binding`, `with-bindings`, `with-bindings*`, `with-local-vars` and
//! `push-thread-bindings` push one frame: each Var it binds receives a
//! thread binding (see [`Var::frames`]), which `deref`, `var-get`, a call of
//! the Var and `set!`/`var-set` see and change. The frame is popped when the
//! body ends, also when it fails, and `pop-thread-bindings` pops the one a
//! `push-thread-bindings` pushed. The bootstrap is single-threaded, so the
//! bindings are visible to every function the body calls.
//!
//! A symbol evaluates through the flat global table (see
//! [`crate::namespace`]), so a frame also stores each value in the Var's
//! `ns/name` entry, and in its simple entry when that entry holds the Var's
//! current value, and restores both when it is popped.
//!
//! As on the JVM, only a `^:dynamic` Var can be bound: another one fails
//! with `IllegalStateException` `Can't dynamically bind non-dynamic var`.
//! The `clojure.core` Vars of the interpreter's natives carry no metadata,
//! so they are exempt; `set!`/`var-set` of a Var without a thread binding
//! fails with the JVM's `Can't change/establish root binding` message.

use crate::exceptions::exception;
use crate::{Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{NativeFn, Scope, Value, Var};
use std::rc::Rc;

/// The namespace whose Vars may be bound without `^:dynamic`.
const CORE_NS: &str = "clojure.core";

/// The class of the binding failures, as the JVM throws them.
const ILLEGAL_STATE: &str = "java.lang.IllegalStateException";

/// One Var a frame binds, with the table entries the binding replaced.
struct Bound {
    /// The bound Var.
    var: Rc<Var>,
    /// Each replaced table key with its previous value, `None` when absent.
    saved: Vec<(String, Option<Value>)>,
}

/// The frames pushed and not yet popped, innermost last.
#[derive(Default)]
pub(crate) struct Frames {
    stack: Vec<Vec<Bound>>,
    /// Frames at or below a source binding cannot be popped by evaluated code.
    source_floor: usize,
}

/// Installs `thread-bound?`.
pub(crate) fn install(it: &mut Interp) {
    let thread_bound = |args: &[Value]| {
        args.iter()
            .map(|arg| match arg.unmeta() {
                Value::Var(var) => Ok(var.is_thread_bound()),
                other => Err(format!(
                    "thread-bound? requer vars, recebeu {}",
                    other.type_name()
                )),
            })
            .try_fold(true, |all, bound| Ok(all && bound?))
            .map(Value::Bool)
    };
    let native = NativeFn::new("thread-bound?", thread_bound);
    it.define("thread-bound?", Value::Native(native));
}

/// An `IllegalStateException` with `message`, thrown at `span`.
fn illegal_state(message: String, span: Span) -> Control {
    Control::Thrown(
        exception(ILLEGAL_STATE, Some(&message), Value::Nil, Value::Nil),
        Some(span),
    )
}

/// Whether `var` may receive a thread binding: it is `^:dynamic`, anonymous,
/// or a `clojure.core` Var.
fn bindable(var: &Var) -> bool {
    var.is_anonymous() || &*var.namespace.name == CORE_NS || is_dynamic(&var.meta.borrow())
}

/// Whether the metadata map `meta` has a truthy `:dynamic`.
fn is_dynamic(meta: &Value) -> bool {
    let dynamic = Value::keyword(Name::simple("dynamic"));
    match meta.unmeta() {
        Value::Map(entries) => entries
            .iter()
            .any(|(key, value)| *key == dynamic && value.is_truthy()),
        _ => false,
    }
}

/// The `(var, value)` pairs of a `with-bindings` map.
///
/// # Errors
///
/// Fails for a value that is not a map and for a key that is not a Var.
fn var_map(map: &Value, span: Span) -> Result<Vec<(Rc<Var>, Value)>, Control> {
    let entries = match map.unmeta() {
        Value::Map(entries) => entries.to_vec(),
        Value::Nil => Vec::new(),
        other => {
            let message = format!(
                "with-bindings requer um mapa, recebeu {}",
                other.type_name()
            );
            return Err(EvalError::at(message, span).into());
        }
    };
    entries
        .into_iter()
        .map(|(key, value)| match key.unmeta() {
            Value::Var(var) => Ok((Rc::clone(var), value)),
            other => {
                let message = format!("with-bindings requer vars, recebeu {}", other.type_name());
                Err(EvalError::at(message, span).into())
            }
        })
        .collect()
}

/// The symbols and value forms of a `binding` or `with-local-vars` vector.
fn binding_pairs<'f>(
    form: &str,
    args: &'f [SForm],
    span: Span,
) -> Result<Vec<(&'f Name, &'f SForm)>, Control> {
    let invalid = || {
        Control::from(EvalError::at(
            format!("{form} requer vetor de pares símbolo/valor"),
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
            Form::Symbol(name) => Ok((name, &pair[1])),
            _ => Err(invalid()),
        })
        .collect()
}

impl Interp {
    /// Pushes one frame that binds each Var of `pairs` to its value.
    ///
    /// # Errors
    ///
    /// Throws `IllegalStateException` for a Var that is not `^:dynamic`,
    /// before any Var is bound.
    pub(crate) fn push_frame(
        &mut self,
        pairs: Vec<(Rc<Var>, Value)>,
        span: Span,
    ) -> Result<(), Control> {
        if let Some((var, _)) = pairs.iter().find(|(var, _)| !bindable(var)) {
            let message = format!(
                "Can't dynamically bind non-dynamic var: {}",
                var.qualified_name()
            );
            return Err(illegal_state(message, span));
        }
        let frame = pairs
            .into_iter()
            .map(|(var, value)| self.bind(var, value))
            .collect();
        self.frames.stack.push(frame);
        Ok(())
    }

    /// Gives `var` the thread binding `value` and stores it in the table.
    fn bind(&mut self, var: Rc<Var>, value: Value) -> Bound {
        let keys = self.table_keys(&var);
        let saved = keys
            .into_iter()
            .map(|key| {
                let previous = self.globals.insert(key.clone(), value.clone());
                (key, previous)
            })
            .collect();
        var.frames.borrow_mut().push(value);
        Bound { var, saved }
    }

    /// The table entries that hold `var`'s value: its `ns/name` entry, and
    /// its simple entry when the Var belongs to the current namespace or
    /// that entry holds the Var's current value.
    fn table_keys(&self, var: &Var) -> Vec<String> {
        if var.is_anonymous() {
            return Vec::new();
        }
        let simple = var.name.to_string();
        let current = var.value();
        let own = *var.namespace.name == *self.current_ns;
        let mut keys = vec![var.qualified_name()];
        if own || (current.is_some() && self.globals.get(&simple) == current.as_ref()) {
            keys.push(simple);
        }
        keys
    }

    /// Pops the innermost frame and restores what it replaced.
    ///
    /// # Errors
    ///
    /// Throws `IllegalStateException` when no frame is pushed.
    pub(crate) fn pop_frame(&mut self, span: Span) -> Result<(), Control> {
        if self.frames.stack.len() <= self.frames.source_floor {
            return Err(illegal_state("Pop without matching push".to_string(), span));
        }
        self.restore_frame();
        Ok(())
    }

    /// Restores the top frame. The caller has checked that it exists.
    fn restore_frame(&mut self) {
        let frame = self.frames.stack.pop().expect("active binding frame");
        for bound in frame.into_iter().rev() {
            bound.var.frames.borrow_mut().pop();
            for (key, previous) in bound.saved {
                match previous {
                    Some(value) => self.globals.insert(key, value),
                    None => self.globals.remove(&key),
                };
            }
        }
    }

    /// Binds the current source name across evaluation and restores it on exit.
    pub(crate) fn with_source_binding<T>(
        &mut self,
        name: &str,
        evaluate: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let file = self.intern_var(CORE_NS, "*file*");
        let bound = self.bind(file, Value::str(name));
        let depth = self.frames.stack.len();
        self.frames.stack.push(vec![bound]);
        let previous_floor = std::mem::replace(&mut self.frames.source_floor, depth + 1);
        let result = evaluate(self);
        while self.frames.stack.len() > depth {
            self.restore_frame();
        }
        self.frames.source_floor = previous_floor;
        result
    }

    /// Runs `body` inside a frame that binds `pairs`, and pops the frame
    /// when `body` ends, also when it fails.
    pub(crate) fn within_frame(
        &mut self,
        pairs: Vec<(Rc<Var>, Value)>,
        span: Span,
        body: impl FnOnce(&mut Self) -> E,
    ) -> E {
        self.push_frame(pairs, span)?;
        let result = body(self);
        self.pop_frame(span)?;
        result
    }

    /// Replaces the thread binding of `var` with `value`, in the table too.
    ///
    /// # Errors
    ///
    /// Throws `IllegalStateException` when `var` has no thread binding.
    pub(crate) fn set_thread_binding(&mut self, var: &Var, value: Value, span: Span) -> E {
        if !var.is_thread_bound() {
            let message = format!(
                "Can't change/establish root binding of: {} with set",
                var.name
            );
            return Err(illegal_state(message, span));
        }
        for key in self.table_keys(var) {
            self.globals.insert(key, value.clone());
        }
        if let Some(top) = var.frames.borrow_mut().last_mut() {
            *top = value.clone();
        }
        Ok(value)
    }

    /// `(binding [sym value ...] body...)`: evaluates every value, then runs
    /// the body inside a frame that binds the Var each symbol names in the
    /// code's namespace ([`Interp::resolve_code_var`]).
    pub(crate) fn sf_binding(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let mut pairs = Vec::new();
        for (name, form) in binding_pairs("binding", args, span)? {
            let Some(var) = self.resolve_code_var(name) else {
                let message = format!("binding: var não encontrada: {name}");
                return Err(EvalError::at(message, span).into());
            };
            pairs.push((var, self.eval(form, env)?));
        }
        self.within_frame(pairs, span, |it| it.sf_do(&args[1..], env))
    }

    /// `(with-bindings map body...)`: runs the body inside a frame that
    /// binds each Var key of `map` to its value.
    pub(crate) fn sf_with_bindings(
        &mut self,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let Some((map, body)) = args.split_first() else {
            return Err(EvalError::at("with-bindings requer um mapa", span).into());
        };
        let pairs = var_map(&self.eval(map, env)?, span)?;
        self.within_frame(pairs, span, |it| it.sf_do(body, env))
    }

    /// `(with-bindings* map f & args)`: calls `f` with `args` inside a frame
    /// that binds each Var key of `map` to its value.
    pub(crate) fn sf_with_bindings_call(
        &mut self,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let [map, function, rest @ ..] = args else {
            return Err(EvalError::at("with-bindings* requer mapa e função", span).into());
        };
        let pairs = var_map(&self.eval(map, env)?, span)?;
        let function = self.eval(function, env)?;
        let call_args = rest
            .iter()
            .map(|arg| self.eval(arg, env))
            .collect::<Result<Vec<_>, _>>()?;
        self.within_frame(pairs, span, |it| {
            it.invoke(&function, call_args, Some(span))
        })
    }

    /// `(push-thread-bindings map)` and `(pop-thread-bindings)`.
    pub(crate) fn sf_thread_bindings(
        &mut self,
        name: &str,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        match (name, args) {
            ("push-thread-bindings", [map]) => {
                let pairs = var_map(&self.eval(map, env)?, span)?;
                self.push_frame(pairs, span)?;
            }
            ("pop-thread-bindings", []) => self.pop_frame(span)?,
            _ => return Err(EvalError::at(format!("{name}: aridade errada"), span).into()),
        }
        Ok(Value::Nil)
    }

    /// `(var-set v value)`: replaces the thread binding of Var `v`.
    pub(crate) fn sf_var_set(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [var, value] = args else {
            return Err(EvalError::at("var-set requer var e valor", span).into());
        };
        let Value::Var(var) = self.eval(var, env)?.unmeta().clone() else {
            return Err(EvalError::at("var-set requer var", span).into());
        };
        let value = self.eval(value, env)?;
        self.set_thread_binding(&var, value, span)
    }

    /// `(with-local-vars [name init ...] body...)`: binds each name to a new
    /// anonymous Var and runs the body inside a frame that binds each Var to
    /// its init, evaluated where the names are visible, as on the JVM.
    pub(crate) fn sf_with_local_vars(
        &mut self,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let pairs = binding_pairs("with-local-vars", args, span)?;
        let vars: Vec<(String, Rc<Var>)> = pairs
            .iter()
            .map(|(name, _)| (name.name.clone(), Rc::new(Var::anonymous())))
            .collect();
        let locals = vars
            .iter()
            .map(|(name, var)| (name.clone(), Value::Var(Rc::clone(var))))
            .collect();
        let scope = Some(Scope::child(env.clone(), locals));
        let mut bound = Vec::new();
        for ((_, var), (_, init)) in vars.into_iter().zip(pairs) {
            bound.push((var, self.eval(init, &scope)?));
        }
        self.within_frame(bound, span, |it| it.sf_do(&args[1..], &scope))
    }
}

#[cfg(test)]
#[path = "../tests/unit/dynamic/mod.rs"]
mod tests;

//! Interpreter errors that a `catch` sees as the JVM's exceptions (#1282).
//!
//! The interpreter reports its own failures in Portuguese. Where the JVM
//! throws a specific exception, such as the `clojure.lang.ArityException` of
//! a call with a wrong argument count, the failure carries that exception too
//! as [`Control::Typed`]: a `catch` sees the JVM's class and message, and an
//! uncaught failure keeps the interpreter's diagnostic.
//!
//! The exception is the one the compiled core's runtime hook throws, the
//! same function the native runtime calls (`throw-arity-error`, and for the
//! failed natives [`crate::native_errors`] names `throw-cast-error`,
//! `throw-no-method` or a compiled-core function), so both engines build the
//! same class and message. When the hook is unavailable,
//! the failure stays a plain [`Control::Err`].

use crate::exceptions::exception;
use crate::namespace::CORE_NS;
use crate::native_errors::{native_error, NativeError, Throw};
use crate::{callable_data, Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::Name;
use clojure_value::{Closure, Value};
use std::rc::Rc;

/// The compiled-core function that throws the JVM's `ArityException` of a
/// call: `[n target]`.
const ARITY_HOOK: &str = "throw-arity-error";
/// The interface a called value is cast to.
const CALLABLE: &str = "clojure.lang.IFn";

impl Interp {
    /// Calls the data value `f` with `args`, as [`callable_data::invoke`];
    /// a value that is not callable, or a call with a wrong argument count,
    /// fails with the interpreter's message.
    pub(crate) fn invoke_data(&mut self, f: &Value, args: Vec<Value>, span: Option<Span>) -> E {
        let args = match self.reified_invoke(f, args, span) {
            Ok(result) => return result,
            Err(args) => args,
        };
        let Some(result) = callable_data::invoke(f, &args) else {
            let msg = format!("{} não é chamável", f.type_name());
            return Err(self.not_callable_failure(EvalError { msg, span }, f));
        };
        result.map_err(|msg| {
            let error = EvalError { msg, span };
            match callable_data::rejects_count(f, args.len()) {
                true => self.arity_failure(error, args.len(), f.clone()),
                false => Control::Err(error),
            }
        })
    }

    /// The failure of calling `f`, which is not a function: `error`, with the
    /// JVM's `ClassCastException` to `clojure.lang.IFn`, as the executable's
    /// `cljn_as_fn` throws (#1521).
    fn not_callable_failure(&mut self, error: EvalError, f: &Value) -> Control {
        let cast = NativeError::Cast {
            detail: CALLABLE,
            value: f.clone(),
        };
        match cast.throw() {
            Throw::Call(hook, hook_args) => self.typed_failure(error, hook, hook_args),
            Throw::Exception(..) => Control::Err(error),
        }
    }

    /// The failure of calling `closure` with `count` arguments that none of
    /// its methods accepts. The JVM names the function `ns/name`.
    pub(crate) fn closure_arity_failure(
        &mut self,
        closure: &Rc<Closure>,
        count: usize,
        span: Option<Span>,
    ) -> Control {
        let name = closure.name.as_deref().unwrap_or("fn");
        let msg = format!("aridade errada: {name} recebeu {count} args");
        let ns = closure.ns.as_deref().unwrap_or(self.current_ns.as_str());
        let target = Value::str(format!("{ns}/{name}"));
        self.arity_failure(EvalError { msg, span }, count, target)
    }

    /// The failure of native `native` called with `args`: `error`, with the
    /// JVM's exception when [`native_error`] names one.
    pub(crate) fn native_failure(
        &mut self,
        native: &str,
        args: &[Value],
        error: EvalError,
    ) -> Control {
        match native_error(native, args).map(NativeError::throw) {
            Some(Throw::Call(hook, hook_args)) => self.typed_failure(error, hook, hook_args),
            Some(Throw::Exception(class, message)) => Control::Typed(
                error,
                exception(class, message.as_deref(), Value::Nil, Value::Nil),
            ),
            None => Control::Err(error),
        }
    }

    /// `error` together with the `ArityException` of passing `count`
    /// arguments to `target`: a JVM function name, or the data value called.
    fn arity_failure(&mut self, error: EvalError, count: usize, target: Value) -> Control {
        let count = Value::Int(i64::try_from(count).unwrap_or(i64::MAX));
        self.typed_failure(error, ARITY_HOOK, vec![count, target])
    }

    /// `error` together with the exception that `hook` throws for `args`,
    /// or `error` alone when the hook throws none.
    fn typed_failure(&mut self, error: EvalError, hook: &str, args: Vec<Value>) -> Control {
        match self.hook_exception(hook, args) {
            Some(exception) => Control::Typed(error, exception),
            None => Control::Err(error),
        }
    }

    /// The exception that the compiled-core hook `hook` throws for `args`,
    /// or `None` when the hook does not resolve or does not throw.
    fn hook_exception(&mut self, hook: &str, args: Vec<Value>) -> Option<Value> {
        let qualified = format!("{CORE_NS}/{hook}");
        if !self.globals.contains_key(&qualified) {
            self.load_on_demand(&Name::qualified(CORE_NS, hook)).ok()?;
        }
        let function = self.globals.get(&qualified)?.clone();
        match self.invoke(&function, args, None) {
            Err(Control::Thrown(exception, _)) => Some(exception),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/jvm_errors/mod.rs"]
mod tests;

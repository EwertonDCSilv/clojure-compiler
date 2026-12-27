//! Compiler Vars and `set!` while macros expand (#1223).
//!
//! Gloss and camel-snake-kebab load helper namespaces that run
//! `(set! *warn-on-reflection* true)`, and macros read `*unchecked-math*` or
//! `*assert*`. On the JVM the compiler and `clojure.main` bind these Vars
//! while a file compiles, so `set!` changes them; [`COMPILER_VARS`] are
//! installed with the JVM defaults and are always settable here.
//!
//! `set!` of another Var works only while it has a thread binding (see
//! [`crate::dynamic`]) and the change ends with that binding, as on the
//! JVM; otherwise it throws `IllegalStateException` with the JVM's message,
//! `Can't change/establish root binding of: <name> with set`. A symbol is the
//! usual target; a registered host member place `(.m target)` is the
//! one-argument member call `(.m target value)` (#1345), as in the analyzer.

use crate::{EvalError, Interp, E};
use clojure_expand::host_classes::JdkEmulation;
use clojure_expand::interop_call::member_set;
use clojure_span::Span;
use clojure_syntax::{Form, SForm};
use clojure_value::{Scope, Value};
use std::rc::Rc;

/// The Vars the compiler binds while a file compiles, with their defaults.
pub(crate) const COMPILER_VARS: [(&str, bool); 3] = [
    ("*warn-on-reflection*", false),
    ("*unchecked-math*", false),
    ("*assert*", true),
];

/// Installs the compiler Vars and the default source name into `it`.
pub(crate) fn install(it: &mut Interp) {
    for (name, value) in COMPILER_VARS {
        it.define(name, Value::Bool(value));
    }
    it.define("clojure.core/*file*", Value::str("NO_SOURCE_FILE"));
    it.define("*file*", Value::str("NO_SOURCE_FILE"));
}

impl Interp {
    /// `(set! name value)`: replaces the thread binding of the Var `name`
    /// names, or stores `value` in a compiler Var, and returns it; a host
    /// member place evaluates its one-argument member call.
    ///
    /// # Errors
    ///
    /// A malformed call or a non-symbol target; `IllegalStateException` for
    /// a Var without a thread binding.
    pub(crate) fn sf_set(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [target, value] = args else {
            return Err(EvalError::at("set! requer alvo e valor", span).into());
        };
        if let Some(call) = member_set(args, span, JdkEmulation::Enabled) {
            return self.eval(&call, env);
        }
        let Form::Symbol(name) = target.node.strip_meta() else {
            return Err(EvalError::at("set! requer um símbolo no bootstrap", target.span).into());
        };
        let var = self.resolve_code_var(name);
        let compiler_var = COMPILER_VARS.iter().any(|(var, _)| *var == name.name);
        let value = self.eval(value, env)?;
        match var {
            Some(var) if var.is_thread_bound() || !compiler_var => {
                self.set_thread_binding(&var, value, span)
            }
            _ if compiler_var => {
                self.define(name.name.clone(), value.clone());
                Ok(value)
            }
            _ => {
                let message = format!("Can't change/establish root binding of: {name} with set");
                Err(EvalError::at(message, span).into())
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/compiler_vars/mod.rs"]
mod tests;

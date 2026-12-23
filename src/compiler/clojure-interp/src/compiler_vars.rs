//! Compiler Vars and `set!` while macros expand (#1223).
//!
//! Gloss and camel-snake-kebab load helper namespaces that run
//! `(set! *warn-on-reflection* true)`, and macros read `*unchecked-math*` or
//! `*assert*`. On the JVM the compiler and `clojure.main` bind these Vars
//! while a file compiles, so `set!` changes them; [`COMPILER_VARS`] are
//! installed with the JVM defaults and are always settable here.
//!
//! `set!` of another global works only while a `binding` form binds it
//! ([`Interp::bound_vars`]) and the change ends with that form, as the JVM's
//! thread binding does; otherwise it fails with the JVM's message,
//! `Can't change/establish root binding of: <name> with set`. Only a symbol
//! target is supported: field and instance-member targets are not.

use crate::{EvalError, Interp, E};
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

/// Installs [`COMPILER_VARS`] into `it`.
pub(crate) fn install(it: &mut Interp) {
    for (name, value) in COMPILER_VARS {
        it.define(name, Value::Bool(value));
    }
}

impl Interp {
    /// `(set! name value)`: stores `value` in a compiler Var or in a global a
    /// `binding` form binds, and returns it.
    ///
    /// # Errors
    ///
    /// A malformed call, a non-symbol target, or a global that nothing binds.
    pub(crate) fn sf_set(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [target, value] = args else {
            return Err(EvalError::at("set! requer alvo e valor", span).into());
        };
        let Form::Symbol(name) = target.node.strip_meta() else {
            return Err(EvalError::at("set! requer um símbolo no bootstrap", target.span).into());
        };
        let settable = COMPILER_VARS.iter().any(|(var, _)| *var == name.name)
            || self.bound_vars.contains(&name.name);
        if !settable {
            let message = format!(
                "Can't change/establish root binding of: {} with set",
                name.name
            );
            return Err(EvalError::at(message, span).into());
        }
        let value = self.eval(value, env)?;
        self.globals.insert(name.name.clone(), value.clone());
        Ok(value)
    }
}

#[cfg(test)]
#[path = "../tests/unit/compiler_vars/mod.rs"]
mod tests;

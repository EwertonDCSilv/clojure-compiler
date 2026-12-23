//! Forms that let a build-time macro inspect the build session (#874, #1071,
//! #1073): `resolve`, `ns-resolve`, `eval`, `macroexpand-1`, `macroexpand`,
//! `instance?` and `class?`.
//!
//! On the JVM these are functions. The interpreter dispatches them as special
//! forms, because they read the interpreter's globals and bootstrap macros,
//! which a Rust native cannot reach; they therefore work only in operator
//! position. Their limits:
//!
//! - `eval` evaluates a data form in the session's global environment, without
//!   the namespace's user macros; compiled programs have no `eval` (#539);
//! - `macroexpand-1` and `macroexpand` expand the interpreter's bootstrap
//!   macros, whose expansion can differ from the JVM's (`defn`, `if-not`,
//!   `cond`); any other form, a user macro call included, returns unchanged;
//! - `ns-resolve` and `resolve` return the global's value, since the bootstrap
//!   has no Var objects, or nil;
//! - `instance?` and `class?` take a class name written as a symbol, from the
//!   classes in [`classes`], because the interpreter has no class values.

use crate::{form_to_value, value_to_form, Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::{Form, SForm};
use clojure_value::{Scope, Value};
use std::rc::Rc;

#[path = "classes.rs"]
mod classes;

/// The names this module dispatches, unqualified or as `clojure.core/...`.
const REFLECTIVE: [&str; 7] = [
    "resolve",
    "ns-resolve",
    "eval",
    "macroexpand-1",
    "macroexpand",
    "instance?",
    "class?",
];

/// Whether `name` is one of the reflective forms of this module.
pub(crate) fn reflective(name: &str) -> bool {
    REFLECTIVE.contains(&name)
}

impl Interp {
    /// Evaluates the reflective form `name` with its unevaluated `args`.
    ///
    /// # Errors
    ///
    /// Returns an arity or argument-type error, an unknown class, or the
    /// failure of an evaluated argument or form.
    pub(crate) fn reflect(
        &mut self,
        name: &str,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        match name {
            "resolve" => self.sf_resolve(args, env, span),
            "ns-resolve" => self.ns_resolve(args, env, span),
            "eval" => {
                let form = self.data_form(one_arg(name, args, span)?, env, span)?;
                self.eval(&form, &None)
            }
            "macroexpand-1" => {
                let form = self.data_form(one_arg(name, args, span)?, env, span)?;
                Ok(form_to_value(
                    &self.expand_once(&form, span)?.unwrap_or(form),
                ))
            }
            "macroexpand" => {
                let mut form = self.data_form(one_arg(name, args, span)?, env, span)?;
                while let Some(expanded) = self.expand_once(&form, span)? {
                    form = expanded;
                }
                Ok(form_to_value(&form))
            }
            "instance?" => self.instance(args, env, span),
            _ => self.class_p(one_arg(name, args, span)?, env),
        }
    }

    /// `(ns-resolve ns sym)`: the global `sym` names in namespace `ns`, a
    /// symbol as `*ns*` is here, else its unqualified global, else nil.
    fn ns_resolve(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [ns, sym] = args else {
            return Err(EvalError::at("ns-resolve requer namespace e símbolo", span).into());
        };
        let (Value::Symbol(ns), Value::Symbol(sym)) = (
            self.eval(ns, env)?.unmeta().clone(),
            self.eval(sym, env)?.unmeta().clone(),
        ) else {
            return Err(EvalError::at("ns-resolve requer dois símbolos", span).into());
        };
        let found = match sym.ns {
            Some(_) => self.qualified_global(&sym),
            None => self
                .globals
                .get(&format!("{}/{}", ns.name, sym.name))
                .or_else(|| self.globals.get(&sym.name)),
        };
        Ok(found.cloned().unwrap_or(Value::Nil))
    }

    /// The form that evaluating `arg` produces as data.
    fn data_form(
        &mut self,
        arg: &SForm,
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> Result<SForm, Control> {
        let value = self.eval(arg, env)?;
        value_to_form(&value, span).map_err(|msg| EvalError::at(msg, span).into())
    }

    /// One expansion of `form` when it calls a bootstrap macro, else `None`.
    fn expand_once(&mut self, form: &SForm, span: Span) -> Result<Option<SForm>, Control> {
        let Form::List(items) = form.node.strip_meta() else {
            return Ok(None);
        };
        let Some(Form::Symbol(head)) = items.first().map(|head| head.node.strip_meta()) else {
            return Ok(None);
        };
        let core = head.ns.is_none() || head.ns.as_deref() == Some("clojure.core");
        if !core || !self.macros.contains(head.name.as_str()) {
            return Ok(None);
        }
        let name = head.name.clone();
        self.expand_macro(&name, &items[1..], span).map(Some)
    }

    /// `(instance? Class x)`: whether `x` is an instance of the named class.
    fn instance(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [class, value] = args else {
            return Err(EvalError::at("instance? requer classe e valor", span).into());
        };
        let Form::Symbol(class) = class.node.strip_meta() else {
            return Err(EvalError::at("instance? requer o nome de uma classe", span).into());
        };
        let value = self.eval(value, env)?;
        classes::instance(&class.to_string(), value.unmeta())
            .map(Value::Bool)
            .ok_or_else(|| {
                EvalError::at(
                    format!("instance?: classe desconhecida no bootstrap: {class}"),
                    span,
                )
                .into()
            })
    }

    /// `(class? x)`: true for a known class name written as a symbol; any
    /// other argument is evaluated, and no interpreter value is a class.
    fn class_p(&mut self, arg: &SForm, env: &Option<Rc<Scope>>) -> E {
        if let Form::Symbol(name) = arg.node.strip_meta() {
            if classes::known(&name.to_string()) {
                return Ok(Value::Bool(true));
            }
        }
        self.eval(arg, env).map(|_| Value::Bool(false))
    }
}

/// The single argument of reflective form `name`.
fn one_arg<'a>(name: &str, args: &'a [SForm], span: Span) -> Result<&'a SForm, Control> {
    match args {
        [arg] => Ok(arg),
        _ => Err(EvalError::at(format!("{name} requer 1 argumento"), span).into()),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/reflection/mod.rs"]
mod tests;

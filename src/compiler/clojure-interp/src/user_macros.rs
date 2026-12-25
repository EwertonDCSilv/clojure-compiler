//! Macros that interpreted code defines with `defmacro` (#1234).
//!
//! `defmacro` reads its form with the grammar the CLI's build-time expander
//! uses ([`clojure_expand::defmacro`]), defines a Var holding a function whose
//! arities receive `&form` and `&env` before the declared parameters, and
//! registers that function as a user macro under its simple name and under
//! `ns/name`. A later call whose head names it, and which neither a local nor
//! a special form of the same name shadows, expands through
//! [`Interp::expand_user`], with `&env` mapping the visible locals, and
//! evaluates the expansion, so `run` and macro bodies see the same macros
//! that `macroexpand` sees.

use crate::{Control, EvalError, Interp, E};
use clojure_expand::defmacro::{macro_arity, parse_defmacro};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{Scope, Value};
use std::rc::Rc;

impl Interp {
    /// Evaluates `(defmacro name doc? attr-map? arities…)`, given as `items`
    /// with the call `span`: defines the Var `name` in the current namespace,
    /// registers its function as a macro, and returns the Var.
    ///
    /// The macro body is not expanded here; nested macro calls expand when
    /// the function runs, as every interpreted body does.
    pub(crate) fn sf_defmacro(&mut self, items: &[SForm], span: Span) -> E {
        let form = Spanned::new(Form::List(items.to_vec()), span);
        let definition =
            parse_defmacro(&form).map_err(|error| EvalError::at(error.message, span))?;
        let name = Spanned::new(Form::sym(definition.name.as_str()), span);
        // Core-qualified: a namespace may exclude `fn` (#1296).
        let mut function = vec![clojure_expand::core_symbol("fn", span), name.clone()];
        for (params, body) in &definition.methods {
            function.push(macro_arity(params, body.to_vec(), &form));
        }
        let def = [
            Spanned::new(Form::sym("def"), span),
            name,
            Spanned::new(Form::List(function), span),
        ];
        let var = self.eval(&Spanned::new(Form::List(def.to_vec()), span), &None)?;
        let macro_fn = self
            .get_global(&definition.name)
            .cloned()
            .unwrap_or(Value::Nil);
        let qualified = format!("{}/{}", self.current_ns, definition.name);
        self.define_macro(qualified, macro_fn.clone());
        self.define_macro(definition.name, macro_fn);
        Ok(var)
    }

    /// The expansion of the call `items` at `span` when its head names a user
    /// macro, else `None`. An unqualified special form stays the special form
    /// even when the namespace defines a macro of its name, which is reached
    /// qualified (#927), and a local of `env` shadows the macro.
    pub(crate) fn expand_user_call(
        &mut self,
        items: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> Result<Option<SForm>, Control> {
        if self.user_macros.is_empty() {
            return Ok(None);
        }
        let Some(Form::Symbol(head)) = items.first().map(|head| head.node.strip_meta()) else {
            return Ok(None);
        };
        let local = |n: &str| env.as_ref().is_some_and(|scope| scope.lookup(n).is_some());
        let reserved = matches!(
            clojure_expand::classify_head(head, &local, self.code_core_env()),
            clojure_expand::Head::Special(_) | clojure_expand::Head::Local
        );
        // The code of a `clojure.core` function sees no user macro
        // unqualified, so a namespace that defines its own `and`, as
        // clojure.spec.alpha does, leaves the core's `and` to the core
        // (#1255). `macroexpand` of data still resolves in the current one.
        let core_code = head.ns.is_none() && self.code_ns() == "clojure.core";
        let Some(macro_fn) = (!reserved && !core_code)
            .then(|| self.user_macro(head))
            .flatten()
        else {
            return Ok(None);
        };
        let form = Spanned::new(Form::List(items.to_vec()), span);
        self.expand_user(&macro_fn, &form, macro_env(env), span)
            .map(Some)
    }
}

/// The `&env` of a macro called with `env` visible: a map from each local
/// symbol to `nil`, as the CLI's expander passes it, or `nil` at top level.
/// Unlike the JVM, the values are not `LocalBinding` objects.
fn macro_env(env: &Option<Rc<Scope>>) -> Value {
    let names = env.as_ref().map(|scope| scope.names()).unwrap_or_default();
    if names.is_empty() {
        return Value::Nil;
    }
    let pairs = names
        .into_iter()
        .map(|name| (Value::symbol(Name::simple(name)), Value::Nil))
        .collect();
    Value::Map(clojure_value::PMap::from_pairs(pairs))
}

#[cfg(test)]
#[path = "../tests/unit/user_macros/mod.rs"]
mod tests;

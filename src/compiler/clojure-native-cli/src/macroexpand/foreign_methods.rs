//! Methods one namespace adds to another namespace's build-time multimethod
//! (#1091).
//!
//! On the JVM, `(defmethod t/assert-expr 'roughly [msg form] ...)` in any
//! namespace changes how `clojure.test/is` expands from then on, because
//! macros and multimethods share one runtime. Here each macro namespace has
//! its own interpreter, so a top-level `defmethod` whose multimethod a macro
//! namespace defined with `defmulti` is also registered in that namespace's
//! interpreter: the method fn and its dispatch value are evaluated in the
//! defining namespace's interpreter, where its helpers and aliases resolve,
//! and the multimethod receives a native that runs the method there. The
//! compiled program keeps the `defmethod` for run time.
//!
//! A namespace without macros gets a scratch interpreter with the `ns` form
//! and the definitions that precede the `defmethod`. Its helpers do not see
//! the functions of the namespaces it requires.

use super::definition::{definition_name, head_is, DEFINITION_HEADS};
use super::namespace::NamespaceMacros;
use super::{unavailable, GroupExpander};
use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};

/// The parts of a top-level `defmethod` for another namespace's multimethod.
struct ForeignMethod<'f> {
    /// The namespace whose interpreter defines the multimethod.
    target: String,
    /// The multimethod's simple name.
    name: String,
    dispatch: &'f SForm,
    /// The method as a `(fn ...)` form.
    method: SForm,
}

impl GroupExpander<'_> {
    /// Registers top-level `form`, when it is a `defmethod` of a multimethod
    /// that another macro namespace defined, in that namespace's interpreter,
    /// so its later expansions dispatch to the method. `earlier` holds the
    /// expanded forms before `form`.
    ///
    /// # Errors
    ///
    /// Returns E0130 when the method, its dispatch value or the registration
    /// fails in an interpreter.
    pub(super) fn add_foreign_method(
        &mut self,
        form: &SForm,
        earlier: &[SForm],
    ) -> Result<(), Diagnostic> {
        let Some(foreign) = self.foreign_method(form) else {
            return Ok(());
        };
        let label = format!("{}/{}", foreign.target, foreign.name);
        let failure = |message: String| {
            Diagnostic::error(
                "E0130",
                format!("erro ao registrar defmethod de {label} em build-time: {message}"),
            )
            .with_span(form.span)
        };
        let (dispatch, method) = match self.own.as_mut() {
            Some(own) => own.foreign_method(foreign.dispatch, &foreign.method, &label),
            None => {
                self.scratch(earlier)?
                    .foreign_method(foreign.dispatch, &foreign.method, &label)
            }
        }
        .map_err(failure)?;
        // INVARIANT: `foreign_method` only matches a namespace in the registry.
        let Some(target) = self.registry.get_mut(&foreign.target) else {
            return Ok(());
        };
        target
            .add_method(&foreign.name, dispatch, method)
            .map_err(failure)
    }

    /// The parts of `form` when it is a `defmethod` whose target resolves,
    /// through an alias, a full namespace name or a refer, to a multimethod
    /// that another registered macro namespace defined.
    fn foreign_method<'f>(&self, form: &'f SForm) -> Option<ForeignMethod<'f>> {
        if !head_is(form, &["defmethod"]) {
            return None;
        }
        let Form::List(items) = form.node.strip_meta() else {
            return None;
        };
        let [_, head, dispatch, tail @ ..] = items.as_slice() else {
            return None;
        };
        let Form::Symbol(symbol) = head.node.strip_meta() else {
            return None;
        };
        let defines = |target: &str| {
            target != self.namespace
                && self
                    .registry
                    .get(target)
                    .is_some_and(|macros| macros.is_multimethod(&symbol.name))
        };
        let target = match symbol.ns.as_deref() {
            Some(qualifier) => Some(self.refs.alias(qualifier).unwrap_or(qualifier)),
            None => self.refs.refer_targets(&symbol.name).find(|t| defines(t)),
        }
        .filter(|target| defines(target))?;
        let mut method = vec![Spanned::new(Form::sym("fn"), form.span)];
        method.extend(tail.iter().cloned());
        Some(ForeignMethod {
            target: target.to_owned(),
            name: symbol.name.clone(),
            dispatch,
            method: Spanned::new(Form::List(method), form.span),
        })
    }

    /// An interpreter for this namespace, which defines no macros, with its
    /// `ns` form and the definitions among `earlier`.
    fn scratch(&self, earlier: &[SForm]) -> Result<NamespaceMacros, Diagnostic> {
        let mut scratch = NamespaceMacros::new(self.session).map_err(unavailable)?;
        for form in earlier {
            if head_is(form, &["ns"]) {
                scratch.enter_namespace(form);
            } else if head_is(form, &DEFINITION_HEADS) {
                scratch.remember(form, definition_name(form));
            }
        }
        Ok(scratch)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macroexpand/foreign_methods/mod.rs"]
mod tests;

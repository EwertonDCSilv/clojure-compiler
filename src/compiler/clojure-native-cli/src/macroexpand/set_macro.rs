//! Top-level `(.setMacro #'f)` in the build-time expander (#1269).
//!
//! potemkin and state-flow define a function that takes `&form` and `&env`
//! first and then turn its Var into a macro with `.setMacro`. On the JVM the
//! forms that follow call it as a macro. The expander does the same: the
//! interpreter of the namespace evaluates the call, which marks the Var
//! `:macro true` and registers the function under its names, and the macro
//! table learns the name, so later calls expand. The compiled program keeps
//! both the function and the call, which at run time only marks the Var.

use super::definition::head_is;
use super::{expansion_failure, unavailable, GroupExpander};
use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};

/// The simple name `f` of a top-level `(.setMacro #'f)` or
/// `(.setMacro (var f))` form, else `None`.
pub(super) fn set_macro_target(form: &SForm) -> Option<String> {
    if !head_is(form, &[".setMacro"]) {
        return None;
    }
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [_, target] = items.as_slice() else {
        return None;
    };
    let Form::List(var) = target.node.strip_meta() else {
        return None;
    };
    match var.as_slice() {
        [head, name] if head.node.strip_meta() == &Form::sym("var") => {
            match name.node.strip_meta() {
                Form::Symbol(symbol) if symbol.ns.is_none() => Some(symbol.name.clone()),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether top-level `form` defines a macro of its namespace: a `defmacro`
/// or a `.setMacro` call.
pub(super) fn defines_macro(form: &SForm) -> bool {
    head_is(form, &["defmacro"]) || set_macro_target(form).is_some()
}

impl GroupExpander<'_> {
    /// Makes the function `name` a macro of this namespace after the
    /// top-level `.setMacro` call `form`.
    ///
    /// # Errors
    ///
    /// E0130 when the namespace has no macro table or its interpreter cannot
    /// evaluate the call or the function, such as a skipped definition.
    pub(super) fn set_macro(&mut self, form: &SForm, name: &str) -> Result<(), Diagnostic> {
        let Some(own) = self.own.as_mut() else {
            return Err(unavailable("namespace sem tabela de macros".into()).with_span(form.span));
        };
        own.remember(form, name.to_owned());
        let function = Spanned::new(Form::sym(name), form.span);
        own.install(&self.namespace, name, false, &function)
            .map_err(|message| expansion_failure(form, name, &message, own))?;
        self.pending.remove(name);
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macroexpand/set_macro/mod.rs"]
mod tests;

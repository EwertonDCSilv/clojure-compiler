//! Top-level `(.setMacro #'f)` in the build-time expander (#1269).
//!
//! potemkin and state-flow define a function that takes `&form` and `&env`
//! first and then turn its Var into a macro with `.setMacro`. On the JVM the
//! forms that follow call it as a macro. The expander does the same: the
//! interpreter of the namespace evaluates the call, which marks the Var
//! `:macro true` and registers the function under its names, and the macro
//! table learns the name, so later calls expand. The compiled program keeps
//! both the function and the call, which at run time only marks the Var.
//!
//! state-flow.api also re-exports macros as `(def flow #'state-flow.core/flow)`
//! followed by `(.setMacro #'flow)` (#1308). On the JVM the Var's value is the
//! other macro's Var, which calls its function, so `flow` expands as the
//! original macro. The expander records such `def`s and makes the name an
//! alias of the macro the Var names, of this namespace or a required one.
//! The compiled program has no macro functions, so `(var m)` of a user macro
//! becomes the compiled core's `__cljn-macro-var` call, as a core macro's Var
//! does in the analyzer (#1301).

use super::definition::head_is;
use super::{expansion_failure, unavailable, GroupExpander, Owner};
use clojure_diagnostics::Diagnostic;
use clojure_expand::LexicalScope;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::Value;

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

/// The name and the target of a top-level `(def name (var target))` or
/// `(def name #'target)`, whose value is another Var, else `None`. The init
/// may already be the [`macro_var_form`] of a user macro's Var.
pub(super) fn var_alias(form: &SForm) -> Option<(String, Name)> {
    if !head_is(form, &["def"]) {
        return None;
    }
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [_, name, init] = items.as_slice() else {
        return None;
    };
    match name.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() => Some((name.name.clone(), var_target(init)?)),
        _ => None,
    }
}

/// The symbol that `(var target)` or `(clojure.core/__cljn-macro-var (quote
/// target))` form `init` names, else `None`.
fn var_target(init: &SForm) -> Option<Name> {
    let Form::List(items) = init.node.strip_meta() else {
        return None;
    };
    let [head, target] = items.as_slice() else {
        return None;
    };
    let target = match head.node.strip_meta() {
        Form::Symbol(head) if *head == Name::simple("var") => target,
        Form::Symbol(head) if *head == Name::qualified("clojure.core", "__cljn-macro-var") => {
            quoted(target)?
        }
        _ => return None,
    };
    match target.node.strip_meta() {
        Form::Symbol(symbol) => Some(symbol.clone()),
        _ => None,
    }
}

/// The form that `(quote form)` quotes, else `None`.
fn quoted(form: &SForm) -> Option<&SForm> {
    match form.node.strip_meta() {
        Form::List(items) => match items.as_slice() {
            [head, quoted] if head.node.strip_meta() == &Form::sym("quote") => Some(quoted),
            _ => None,
        },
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
        let aliased = self.aliased_macro(name, form)?;
        let Some(own) = self.own.as_mut() else {
            return Err(unavailable("namespace sem tabela de macros".into()).with_span(form.span));
        };
        if let Some(aliased) = aliased {
            match aliased {
                Aliased::Own(function) => own.install_value(&self.namespace, name, function),
                Aliased::Foreign(target, forwarded) => {
                    own.install_alias(&self.namespace, name, target, forwarded)
                }
            }
            self.pending.remove(name);
            return Ok(());
        }
        own.remember(form, name.to_owned());
        let function = Spanned::new(Form::sym(name), form.span);
        own.install(&self.namespace, name, false, &function)
            .map_err(|message| expansion_failure(form, name, &message, own))?;
        self.pending.remove(name);
        Ok(())
    }
}

/// `(clojure.core/__cljn-macro-var (quote namespace/name))` at `span`: the
/// Var of a user macro in the compiled program.
fn macro_var_form(namespace: &str, name: &str, span: Span) -> SForm {
    let form = |node: Form| Spanned::new(node, span);
    form(Form::List(vec![
        form(Form::Symbol(Name::qualified(
            "clojure.core",
            "__cljn-macro-var",
        ))),
        form(Form::List(vec![
            form(Form::sym("quote")),
            form(Form::Symbol(Name::qualified(namespace, name))),
        ])),
    ]))
}

impl GroupExpander<'_> {
    /// The compiled form of `(var m)`, the list `items` at `span`, when `m`
    /// names a macro of this namespace or a required one (#1308), else
    /// `None`. A target the expander rejects, such as another namespace's
    /// private macro, keeps the form, so the analyzer reports it.
    pub(super) fn macro_var(
        &self,
        items: &[SForm],
        span: Span,
        scope: &LexicalScope,
    ) -> Option<SForm> {
        let [head, target] = items else {
            return None;
        };
        if head.node.strip_meta() != &Form::sym("var") {
            return None;
        }
        let (owner, name) = self
            .resolve(std::slice::from_ref(target), span, scope)
            .ok()??;
        let namespace = match &owner {
            Owner::Own => self.namespace.as_str(),
            Owner::Foreign(namespace) => namespace.as_str(),
        };
        Some(macro_var_form(namespace, &name, span))
    }

    /// The macro that `name` stands for when an earlier top-level `def` made
    /// its value the Var of a macro (#1308), or `None` when `name` was not
    /// defined that way or its target names no macro.
    ///
    /// # Errors
    ///
    /// E0134 or E0135 when the target is a macro defined later or another
    /// namespace's private macro, as a call of it would report.
    fn aliased_macro(&self, name: &str, form: &SForm) -> Result<Option<Aliased>, Diagnostic> {
        let Some(target) = self.var_aliases.get(name) else {
            return Ok(None);
        };
        let head = [Spanned::new(Form::Symbol(target.clone()), form.span)];
        let scope = LexicalScope::default();
        let Some((owner, macro_name)) = self.resolve(&head, form.span, &scope)? else {
            return Ok(None);
        };
        let (owner, macro_name) = self.dealiased(owner, macro_name);
        Ok(match owner {
            Owner::Own => self
                .own
                .as_ref()
                .and_then(|own| own.own_macro(&macro_name))
                .map(Aliased::Own),
            Owner::Foreign(namespace) => {
                let macros = self.registry.get(&namespace);
                let forwarded = macros.and_then(|m| m.forwarded_macro(&namespace, &macro_name));
                forwarded.map(|native| Aliased::Foreign((namespace, macro_name), native))
            }
        })
    }

    /// The macro that resolved macro `name` of `owner` runs: the target of
    /// an alias that a `def` and `.setMacro` of another namespace's macro
    /// made (#1308), else `name` itself.
    pub(super) fn dealiased(&self, owner: Owner, name: String) -> (Owner, String) {
        let macros = match &owner {
            Owner::Own => self.own.as_ref(),
            Owner::Foreign(namespace) => self.registry.get(namespace),
        };
        match macros.and_then(|macros| macros.alias_target(&name)) {
            Some((namespace, target)) => (Owner::Foreign(namespace), target),
            None => (owner, name),
        }
    }
}

/// The macro an alias stands for: a function of this namespace, or another
/// namespace's macro with its forwarding native.
enum Aliased {
    Own(Value),
    Foreign((String, String), Value),
}

#[cfg(test)]
#[path = "../../tests/unit/macroexpand/set_macro/mod.rs"]
mod tests;

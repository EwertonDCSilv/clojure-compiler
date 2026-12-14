//! The `var` special form (`#'x`) in compiled code (issue #366).
//!
//! Native programs have no runtime Var objects behind their top-level names, so
//! `(var x)` builds one on demand: it resolves `x` at build time to the
//! namespace-qualified name of a top-level `def`/`defn`, as the JVM's compiler
//! does, and lowers to
//!
//! ```clojure
//! (clojure.core/__cljn-var (quote ns/x) (fn* [] ns/x) setter)
//! ```
//!
//! The compiled-core `__cljn-var` interns one `clojure.lang.Var` host object per
//! qualified name, so `#'x` is identical each time; `deref` calls the getter,
//! which reads the current value, including a `binding` of a dynamic Var. The
//! getter names `x` qualified, so a local that shadows `x` does not capture it.
//! For a global `def` the setter is `(fn* [v] (__cljn-set-global! ns/x v))`,
//! which `with-bindings` and assignment of active bindings use (#380, #846); a `defn` has no setter (nil), so it cannot
//! be rebound, as a non-dynamic Var on the JVM. Locals and names that are not
//! top-level definitions, such as primitives, cannot be named by `var`.
//!
//! [`expand`] rewrites the `with-bindings` macro to a call of the compiled-core
//! `with-bindings*` with a thunk of its body, as Clojure defines it.

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::primitives::unsupported;
use crate::top_level::mangle;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// `(fn* [v] (__cljn-set-global! qualified v))`: stores `v` in global `def`
/// `qualified`.
fn setter_form(qualified: &Name, span: Span) -> SForm {
    let form = |f: Form| Spanned::new(f, span);
    let value = || form(Form::sym("__cljn_var_value"));
    form(Form::List(vec![
        form(Form::sym("fn*")),
        form(Form::Vector(vec![value()])),
        form(Form::List(vec![
            form(Form::sym("__cljn-set-global!")),
            form(Form::Symbol(qualified.clone())),
            value(),
        ])),
    ]))
}

/// Expands `(with-bindings bindings body...)` to
/// `(clojure.core/with-bindings* bindings (fn* [] body...))`, or returns `None`
/// for another name or a call without the bindings map.
pub(crate) fn expand(name: &str, args: &[SForm], span: Span) -> Option<SForm> {
    if name != "with-bindings" {
        return None;
    }
    let (bindings, body) = args.split_first()?;
    let form = |f: Form| Spanned::new(f, span);
    let mut thunk = vec![form(Form::sym("fn*")), form(Form::Vector(Vec::new()))];
    thunk.extend(body.iter().cloned());
    Some(form(Form::List(vec![
        form(Form::Symbol(Name::qualified(
            "clojure.core",
            "with-bindings*",
        ))),
        bindings.clone(),
        form(Form::List(thunk)),
    ])))
}

/// The form that interns and returns the Var of `qualified`, with `setter` (a
/// setter function form, or nil) for its value.
fn var_form(qualified: Name, setter: SForm, span: Span) -> SForm {
    let form = |f: Form| Spanned::new(f, span);
    let reference = form(Form::Symbol(qualified.clone()));
    let getter = form(Form::List(vec![
        form(Form::sym("fn*")),
        form(Form::Vector(Vec::new())),
        reference,
    ]));
    let quoted = form(Form::List(vec![
        form(Form::sym("quote")),
        form(Form::Symbol(qualified)),
    ]));
    form(Form::List(vec![
        form(Form::Symbol(Name::qualified("clojure.core", "__cljn-var"))),
        quoted,
        getter,
        setter,
    ]))
}

impl Analyzer<'_> {
    /// Whether namespace `ns` defines the top-level name `name`.
    fn defines(&self, ns: &str, name: &str) -> bool {
        let sym = mangle(ns, name);
        self.globals.contains_key(&sym) || self.sigs.contains_key(&sym)
    }

    /// The namespace whose top-level definition `name` names from the current
    /// namespace: through its alias or full namespace when qualified, else the
    /// current namespace, a referred namespace, then `clojure.core`.
    fn var_namespace(&self, name: &Name) -> Option<String> {
        if let Some(q) = &name.ns {
            let target = self
                .aliases
                .get(&self.cur_ns)
                .and_then(|aliases| aliases.get(q))
                .cloned()
                .unwrap_or_else(|| q.clone());
            return self.defines(&target, &name.name).then_some(target);
        }
        if self.defines(&self.cur_ns, &name.name) {
            return Some(self.cur_ns.clone());
        }
        let refers = self.refers.get(&self.cur_ns);
        let referred = refers
            .and_then(|r| r.names.get(&name.name))
            .into_iter()
            .chain(refers.into_iter().flat_map(|r| r.all.iter()))
            .find(|target| self.defines(target, &name.name));
        if let Some(target) = referred {
            return Some(target.clone());
        }
        let core = "clojure.core";
        self.defines(core, &name.name).then(|| core.to_string())
    }

    /// Lowers `(var x)` to the interned Var of the top-level definition `x`.
    ///
    /// # Errors
    ///
    /// E0100 unless the operand is one symbol naming a top-level `def`/`defn`.
    pub(crate) fn analyze_var(&mut self, args: &[SForm], span: Span) -> Result<Ast, Diagnostic> {
        let [operand] = args else {
            return Err(unsupported("var requer exatamente um símbolo", span));
        };
        let Form::Symbol(name) = operand.node.strip_meta() else {
            return Err(unsupported("var requer um símbolo", operand.span));
        };
        let Some(ns) = self.var_namespace(name) else {
            return Err(unsupported(
                format!("var não resolvida: {name} (só defs de nível superior têm Var)"),
                operand.span,
            ));
        };
        let qualified = Name::qualified(&ns, &name.name);
        let setter = if self.globals.contains_key(&mangle(&ns, &name.name)) {
            setter_form(&qualified, span)
        } else {
            Spanned::new(Form::Nil, span)
        };
        self.analyze(&var_form(qualified, setter, span), false)
    }
}

#[cfg(test)]
#[path = "../tests/unit/var_objects/mod.rs"]
mod tests;

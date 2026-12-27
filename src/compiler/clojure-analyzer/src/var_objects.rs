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
//! top-level definitions cannot be named by `var`, except the macros of
//! `clojure.core`: `(var and)` lowers to
//! `(clojure.core/__cljn-macro-var (quote clojure.core/and))`, a Var marked
//! `:macro true` whose value cannot be read natively (#1301). A core primitive
//! with a value form, such as `inc`, gets a Var whose getter returns that
//! value, and so does `(resolve 'inc)` with the symbol written literally
//! (#1355).
//!
//! [`expand`] rewrites the `with-bindings` macro to a call of the compiled-core
//! `with-bindings*` with a thunk of its body, as Clojure defines it, and
//! `with-local-vars` to anonymous Vars bound by that same call (#904).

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

/// Expands `with-bindings` and `with-local-vars` (see the module docs), or
/// returns `None` for another name or a malformed call.
pub(crate) fn expand(name: &str, args: &[SForm], span: Span) -> Option<SForm> {
    match name {
        "with-bindings" => {
            let (bindings, body) = args.split_first()?;
            Some(with_bindings_call(bindings.clone(), body, span))
        }
        "with-local-vars" => expand_with_local_vars(args, span),
        _ => None,
    }
}

/// `(clojure.core/with-bindings* bindings (fn* [] body...))`.
fn with_bindings_call(bindings: SForm, body: &[SForm], span: Span) -> SForm {
    let form = |f: Form| Spanned::new(f, span);
    let mut thunk = vec![form(Form::sym("fn*")), form(Form::Vector(Vec::new()))];
    thunk.extend(body.iter().cloned());
    form(Form::List(vec![
        form(Form::Symbol(Name::qualified(
            "clojure.core",
            "with-bindings*",
        ))),
        bindings,
        form(Form::List(thunk)),
    ]))
}

/// Expands `(with-local-vars [x init ...] body...)` as Clojure does: each name
/// is bound to a fresh anonymous Var, then the Vars are bound to their initial
/// values while the body runs:
///
/// ```clojure
/// (let* [x (clojure.core/__cljn-local-var) ...]
///   (clojure.core/with-bindings* (clojure.core/hash-map x init ...)
///     (fn* [] body...)))
/// ```
///
/// The initial values are evaluated with the names already bound to their
/// Vars. Returns `None` unless the first argument is a vector of symbol and
/// value pairs.
fn expand_with_local_vars(args: &[SForm], span: Span) -> Option<SForm> {
    let (first, body) = args.split_first()?;
    let Form::Vector(pairs) = first.node.strip_meta() else {
        return None;
    };
    if pairs.len() % 2 != 0 {
        return None;
    }
    let form = |f: Form| Spanned::new(f, span);
    let core = |name: &str| form(Form::Symbol(Name::qualified("clojure.core", name)));
    let mut vars = Vec::new();
    let mut map = vec![core("hash-map")];
    for pair in pairs.chunks_exact(2) {
        let Form::Symbol(_) = pair[0].node.strip_meta() else {
            return None;
        };
        vars.push(pair[0].clone());
        vars.push(form(Form::List(vec![core("__cljn-local-var")])));
        map.push(pair[0].clone());
        map.push(pair[1].clone());
    }
    Some(form(Form::List(vec![
        form(Form::sym("let*")),
        form(Form::Vector(vars)),
        with_bindings_call(form(Form::List(map)), body, span),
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

/// `(clojure.core/__cljn-macro-var (quote clojure.core/name))`: the Var of
/// core macro `name`, which the compiled program has no definition of
/// (#1301).
fn macro_var_form(name: &str, span: Span) -> SForm {
    let form = |f: Form| Spanned::new(f, span);
    form(Form::List(vec![
        form(Form::Symbol(Name::qualified(
            "clojure.core",
            "__cljn-macro-var",
        ))),
        form(Form::List(vec![
            form(Form::sym("quote")),
            form(Form::Symbol(Name::qualified("clojure.core", name))),
        ])),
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
            .chain(refers.into_iter().flat_map(|r| r.all_targets(&name.name)))
            .find(|target| self.defines(target, &name.name));
        if let Some(target) = referred {
            return Some(target.clone());
        }
        let core = "clojure.core";
        self.defines(core, &name.name).then(|| core.to_string())
    }

    /// The form of the Var of the `clojure.core` primitive `name` names from
    /// the current namespace (#1355): `name` unqualified or `clojure.core/`
    /// qualified, naming no top-level definition there and not excluded, and a
    /// primitive that has a value form. Its getter returns the primitive as a
    /// value, as the JVM's Var holds the function, and it has no setter.
    /// `None` otherwise.
    pub(crate) fn primitive_var_form(&self, name: &Name, span: Span) -> Option<SForm> {
        let core = "clojure.core";
        if name.ns.as_deref().is_some_and(|ns| ns != core) || self.var_namespace(name).is_some() {
            return None;
        }
        let excluded = self
            .refers
            .get(&self.cur_ns)
            .is_some_and(|refers| name.ns.is_none() && refers.core_env.shadows_core(&name.name));
        let prim = crate::primitives::prim_of(&name.name).filter(|_| !excluded)?;
        let has_value = crate::prim_values::variadic_value_source(prim).is_some()
            || crate::primitives::prim_value_arity(prim).is_some();
        let qualified = Name::qualified(core, &name.name);
        has_value.then(|| var_form(qualified, Spanned::new(Form::Nil, span), span))
    }

    /// Lowers `(var x)` to the interned Var of the top-level definition `x`.
    ///
    /// # Errors
    ///
    /// E0100 unless the operand is one symbol naming a top-level `def`/`defn`,
    /// a `clojure.core` macro or a `clojure.core` primitive with a value form.
    pub(crate) fn analyze_var(&mut self, args: &[SForm], span: Span) -> Result<Ast, Diagnostic> {
        let [operand] = args else {
            return Err(unsupported("var requer exatamente um símbolo", span));
        };
        let Form::Symbol(name) = operand.node.strip_meta() else {
            return Err(unsupported("var requer um símbolo", operand.span));
        };
        let Some(ns) = self.var_namespace(name) else {
            if crate::runtime_macroexpand::is_core_macro(name) {
                return self.analyze(&macro_var_form(&name.name, span), false);
            }
            if let Some(var) = self.primitive_var_form(name, span) {
                return self.analyze(&var, false);
            }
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

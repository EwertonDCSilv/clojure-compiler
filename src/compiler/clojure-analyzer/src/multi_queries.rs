//! Static queries of multimethods: `get-method` and
//! `(instance? clojure.lang.MultiFn x)` (issue #1002).
//!
//! A native multimethod is a function stub that dispatches through the runtime
//! method table by the ID the analyzer assigns to its `defmulti`; its value
//! carries no mark of being a multimethod. Both queries are therefore resolved
//! when the multimethod is named directly, unqualified, referred, or through a
//! namespace or alias, as test.check names `clojure.test/report`:
//!
//! - `(get-method multi dv)` becomes the runtime lookup
//!   `(__cljn-multi-method <id> dv)`, which follows a call's rules (exact
//!   method, then class methods, then `:default`) and returns nil without one.
//! - `(prefer-method multi x y)` becomes
//!   `(do (clojure.core/__cljn-multi-prefer! <id> x y) multi)`, which records
//!   the preference the core's isa dispatch reads (#1272).
//! - `(instance? clojure.lang.MultiFn x)` is true for such a name and false for
//!   any other expression, which is still evaluated. Unlike the JVM, a
//!   multimethod reached through a local or another function's result is false.
//!
//! `get-method` and `prefer-method` on any other first argument stay
//! unresolved calls.

use crate::analysis::Analyzer;
use crate::ast::{Ast, Callee, Prim, QueryOp};
use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};

/// The class name of multimethods on the JVM.
const MULTI_FN_CLASS: &str = "clojure.lang.MultiFn";

impl Analyzer<'_> {
    /// The runtime ID of the multimethod that `form` names, when `form` is a
    /// symbol that is not a local.
    fn static_multi(&mut self, form: &SForm) -> Option<i64> {
        let Form::Symbol(name) = form.node.strip_meta() else {
            return None;
        };
        if name.ns.is_none() && self.resolve(&name.name).is_some() {
            return None;
        }
        let symbol = self.resolve_top(name.ns.as_deref(), &name.name)?;
        self.multis.get(&symbol).copied()
    }

    /// Lowers `get-method` or `prefer-method`, query `name`, on a named
    /// multimethod, or returns `None` for any other call shape.
    pub(crate) fn analyze_multi_query(
        &mut self,
        name: &str,
        args: &[SForm],
    ) -> Option<Result<Ast, Diagnostic>> {
        match name {
            "get-method" => self.analyze_get_method(args),
            _ => self.analyze_prefer_method(args),
        }
    }

    /// Lowers `(prefer-method multi x y)` on a named multimethod to the core's
    /// preference registration followed by `multi`, or returns `None`.
    fn analyze_prefer_method(&mut self, args: &[SForm]) -> Option<Result<Ast, Diagnostic>> {
        let [multi, preferred, other] = args else {
            return None;
        };
        let id = self.static_multi(multi)?;
        let node = |form: Form| Spanned::new(form, multi.span);
        let register = node(Form::List(vec![
            node(Form::Symbol(Name::qualified(
                "clojure.core",
                "__cljn-multi-prefer!",
            ))),
            node(Form::Int(id)),
            preferred.clone(),
            other.clone(),
        ]));
        let lowered = node(Form::List(vec![
            node(Form::sym("do")),
            register,
            multi.clone(),
        ]));
        Some(self.analyze(&lowered, false))
    }

    /// Lowers `(get-method multi dv)` on a named multimethod to the runtime
    /// lookup, or returns `None` for any other call shape.
    fn analyze_get_method(&mut self, args: &[SForm]) -> Option<Result<Ast, Diagnostic>> {
        let [multi, dispatch] = args else {
            return None;
        };
        let id = self.static_multi(multi)?;
        Some(self.analyze(dispatch, false).map(|dispatch| Ast::Call {
            callee: Callee::Prim(Prim::Query(QueryOp::MultiMethod)),
            args: vec![Ast::Int(id), dispatch],
        }))
    }

    /// Lowers `(instance? clojure.lang.MultiFn x)`, or returns `None` when the
    /// class is another one.
    pub(crate) fn analyze_multi_fn_instance(
        &mut self,
        args: &[SForm],
    ) -> Option<Result<Ast, Diagnostic>> {
        let [class, value] = args else {
            return None;
        };
        let Form::Symbol(name) = class.node.strip_meta() else {
            return None;
        };
        if name.ns.is_some() || self.imported_name(&name.name) != MULTI_FN_CLASS {
            return None;
        }
        if self.static_multi(value).is_some() {
            return Some(Ok(Ast::Bool(true)));
        }
        Some(
            self.analyze(value, false)
                .map(|value| Ast::Do(vec![value, Ast::Bool(false)])),
        )
    }
}

#[cfg(test)]
#[path = "../tests/unit/multi_queries/mod.rs"]
mod tests;

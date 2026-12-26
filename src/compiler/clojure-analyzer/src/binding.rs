//! `binding` of dynamic Vars in compiled code.
//!
//! The supported runtime Vars (`*out*`, `*err*`, `*flush-on-newline*`, `*in*`,
//! `*command-line-args*`) are rebound through nested `__cljn-with-binding` thunks,
//! which restore the previous value on normal and exceptional exit.
//!
//! A form that also binds user-defined globals (issue #283) evaluates every value
//! first, then uses the same Var frames as with-bindings. Both restore the
//! prior value and binding state on normal and exceptional exit. This
//! single-threaded runtime continues to accept any def as a binding target.

use crate::analysis::Analyzer;
use crate::ast::{dyn_var_id, Ast};
use crate::primitives::unsupported;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

impl Analyzer<'_> {
    /// Lowers `binding` to nested runtime rebinding calls and zero-arity thunks.
    ///
    /// The runtime restores each dynamic Var even on exception. Binding values
    /// evaluate in order after the preceding rebind; this differs from the JVM
    /// only when a later value reads a Var already rebound by the same form.
    pub(crate) fn analyze_binding(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let first = args
            .first()
            .ok_or_else(|| unsupported("binding requer vetor de bindings", span))?;
        let Form::Vector(binds) = first.node.strip_meta() else {
            return Err(unsupported("binding requer vetor de bindings", span));
        };
        if binds.len() % 2 != 0 {
            return Err(unsupported("binding: bindings em pares", span));
        }
        let mut pairs: Vec<(i64, SForm)> = Vec::new();
        for pair in binds.chunks_exact(2) {
            let Form::Symbol(nm) = pair[0].node.strip_meta() else {
                return Err(unsupported(
                    "binding: alvo deve ser uma Var dinâmica (símbolo)",
                    pair[0].span,
                ));
            };
            match dyn_var_id(&nm.name) {
                Some(id) => pairs.push((id, pair[1].clone())),
                // A user-defined global (issue #283) takes the general path.
                None => return self.analyze_user_binding(binds, &args[1..], span),
            }
        }
        let sf = |f: Form| SForm::new(f, span);
        let mut acc: Vec<SForm> = args[1..].to_vec();
        for (id, val) in pairs.into_iter().rev() {
            let mut thunk_items = vec![sf(Form::sym("fn*")), sf(Form::Vector(vec![]))];
            thunk_items.extend(acc);
            let thunk = sf(Form::List(thunk_items));
            acc = vec![sf(Form::List(vec![
                sf(Form::sym("__cljn-with-binding")),
                sf(Form::Int(id)),
                val,
                thunk,
            ]))];
        }
        match acc.len() {
            0 => Ok(Ast::Nil),
            1 => self.analyze(&acc[0], false),
            _ => self.analyze_body(&acc, span, false),
        }
    }

    /// Lowers a `binding` form whose targets include user-defined globals.
    ///
    /// # Errors
    ///
    /// Returns E0100 when a target is neither a runtime Var nor a global `def`.
    fn analyze_user_binding(
        &mut self,
        binds: &[SForm],
        body: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let sf = |f: Form| SForm::new(f, span);
        let sym = |text: String| sf(Form::Symbol(Name::simple(text)));
        let base = self.lam;
        self.lam += 1;
        let mut temps = Vec::new();
        for (i, pair) in binds.chunks_exact(2).enumerate() {
            temps.extend([sym(format!("__cljn_bind{base}_{i}")), pair[1].clone()]);
        }
        let mut inner = vec![sf(Form::sym("do"))];
        inner.extend(body.iter().cloned());
        let mut acc = sf(Form::List(inner));
        for (i, pair) in binds.chunks_exact(2).enumerate().rev() {
            let target = pair[0].clone();
            let Form::Symbol(nm) = target.node.strip_meta() else {
                return Err(unsupported(
                    "binding: alvo deve ser uma Var dinâmica (símbolo)",
                    target.span,
                ));
            };
            let temp = sym(format!("__cljn_bind{base}_{i}"));
            let thunk = sf(Form::List(vec![
                sf(Form::sym("fn*")),
                sf(Form::Vector(vec![])),
                acc,
            ]));
            acc = if let Some(id) = dyn_var_id(&nm.name) {
                sf(Form::List(vec![
                    sf(Form::sym("__cljn-with-binding")),
                    sf(Form::Int(id)),
                    temp,
                    thunk,
                ]))
            } else {
                self.global_index(nm, target.span)?;
                let var = sf(Form::List(vec![sf(Form::sym("var")), target]));
                let bindings = sf(Form::Map(vec![(var, temp)]));
                sf(Form::List(vec![
                    sf(Form::Symbol(Name::qualified(
                        "clojure.core",
                        "with-bindings*",
                    ))),
                    bindings,
                    thunk,
                ]))
            };
        }
        let form = sf(Form::List(vec![
            sf(Form::sym("let*")),
            sf(Form::Vector(temps)),
            acc,
        ]));
        self.analyze(&form, false)
    }

    /// The permanent-root index of the global `def` named by `name`.
    fn global_index(&self, name: &Name, span: Span) -> Result<u32, Diagnostic> {
        self.resolve_top(name.ns.as_deref(), &name.name)
            .and_then(|sym| self.globals.get(&sym).copied())
            .ok_or_else(|| {
                unsupported(
                    format!("binding: `{name}` não é Var de runtime nem def global"),
                    span,
                )
            })
    }

    /// Lowers assignment to a global Var. The runtime checks that it has an
    /// active binding and returns the assigned value.
    pub(crate) fn analyze_set_bound_var(
        &mut self,
        target: &SForm,
        value: &SForm,
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let Form::Symbol(name) = target.node.strip_meta() else {
            return Err(unsupported("set! requer uma Var global", target.span));
        };
        if self.global_index(name, target.span).is_err() {
            return Err(
                Diagnostic::error("E0160", "set!: Var de destino não resolvida")
                    .with_span(target.span)
                    .with_help("declare e vincule uma Var dinâmica antes de atribuir a ela"),
            );
        }
        let var = Spanned::new(
            Form::List(vec![
                Spanned::new(Form::sym("var"), target.span),
                target.clone(),
            ]),
            target.span,
        );
        self.resolve_call(
            Some("clojure.core"),
            "__cljn-set-bound-var!",
            &[var, value.clone()],
            span,
        )
    }

    /// Lowers the internal `(__cljn-set-global! global value)`: store `value` in a
    /// global `def` and yield nil.
    ///
    /// # Errors
    ///
    /// Returns E0100 for a malformed call or a target that is not a global `def`.
    pub(crate) fn analyze_set_global(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let [target, value] = args else {
            return Err(unsupported(
                "__cljn-set-global! requer global e valor",
                span,
            ));
        };
        let Form::Symbol(name) = target.node.strip_meta() else {
            return Err(unsupported(
                "__cljn-set-global! requer um símbolo",
                target.span,
            ));
        };
        let index = self.global_index(name, target.span)?;
        let value = self.analyze(value, false)?;
        Ok(Ast::DefGlobal {
            index,
            value: Box::new(value),
        })
    }
}

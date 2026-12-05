//! `binding` of dynamic Vars in compiled code.
//!
//! The supported runtime Vars (`*out*`, `*err*`, `*flush-on-newline*`, `*in*`,
//! `*command-line-args*`) are rebound through nested `__cljn-with-binding` thunks,
//! which restore the previous value on normal and exceptional exit.

use crate::analysis::Analyzer;
use crate::ast::{dyn_var_id, Ast};
use crate::primitives::unsupported;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Form, SForm};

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
        let mut i = 0;
        while i < binds.len() {
            let vf = &binds[i];
            let Form::Symbol(nm) = vf.node.strip_meta() else {
                return Err(unsupported(
                    "binding: alvo deve ser uma Var dinâmica (símbolo)",
                    vf.span,
                ));
            };
            let id = dyn_var_id(&nm.name).ok_or_else(|| {
                unsupported(
                    format!(
                        "binding: `{}` não é Var dinâmica suportada (*out*/*err*/*flush-on-newline*)",
                        nm.name
                    ),
                    vf.span,
                )
            })?;
            pairs.push((id, binds[i + 1].clone()));
            i += 2;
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
}

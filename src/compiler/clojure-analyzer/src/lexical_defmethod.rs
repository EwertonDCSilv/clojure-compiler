//! Runtime registration of a fixed-arity method from lexical code.

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::primitives::unsupported;
use crate::top_level::parse_params;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Form, SForm};

impl Analyzer<'_> {
    /// Registers a closure with the evaluated dispatch key and returns its
    /// multimethod. Uses the same method IDs as top-level registration. The
    /// target resolves as a call of the multimethod does: unqualified, referred,
    /// or through a namespace or alias (`t/report`).
    pub(crate) fn analyze_lexical_defmethod(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let [target, key, params, ..] = args else {
            return Err(unsupported(
                "defmethod requer multimethod, chave e parâmetros",
                span,
            ));
        };
        let Form::Symbol(name) = target.node.strip_meta() else {
            return Err(unsupported(
                "defmethod requer um símbolo de multimethod",
                target.span,
            ));
        };
        // The target resolves as a call of it does (#1069): unqualified,
        // referred, or through an alias or namespace such as `t/report`.
        let symbol = self.resolve_top(name.ns.as_deref(), &name.name);
        let multi = symbol.and_then(|sym| Some((self.multis.get(&sym).copied()?, sym)));
        let (id, symbol) = multi.ok_or_else(|| {
            unsupported(
                format!("defmethod para multimethod desconhecido: {name}"),
                target.span,
            )
        })?;
        if !matches!(parse_params(params), Some((_, None))) {
            return Err(unsupported(
                "defmethod requer parâmetros simples de aridade fixa",
                params.span,
            ));
        }
        let key = self.analyze(key, false)?;
        let closure = self.analyze_fn(&args[2..], span)?;
        Ok(Ast::Do(vec![
            Ast::RegisterMethod {
                method_id: id,
                key: Box::new(key),
                impl_fn: Box::new(closure),
            },
            Ast::FnRef(symbol),
        ]))
    }
}

#[cfg(test)]
#[path = "../tests/unit/lexical_defmethod/mod.rs"]
mod tests;

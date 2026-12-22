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
    /// target may be qualified by any namespace or alias (`t/report`), as a call
    /// of the multimethod may.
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
        // Multimethod names are project-global (ADR-0013), so a qualified target
        // such as `t/report` resolves as its calls do: by the bare name.
        let id = self.multis.get(&name.name).copied().ok_or_else(|| {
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
            Ast::FnRef(name.name.clone()),
        ]))
    }
}

#[cfg(test)]
#[path = "../tests/unit/lexical_defmethod/mod.rs"]
mod tests;

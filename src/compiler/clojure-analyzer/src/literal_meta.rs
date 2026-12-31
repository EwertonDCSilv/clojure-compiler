//! Vector and map literals with explicit metadata (#857, #962).
//!
//! A literal written as `^{:k v} [..]` or `^{:k v} {..}` evaluates its
//! elements and its metadata map in the current scope, then lowers to
//! `__cljn-vec-with-meta`, the runtime entry that copies a persistent vector,
//! map or record with new metadata. A literal without metadata stays a plain
//! `VecLit` or `MapLit`. Quoted literals are handled by `quote`.

use crate::analysis::Analyzer;
use crate::ast::{Ast, Callee, Prim, QueryOp};
use clojure_diagnostics::Diagnostic;
use clojure_syntax::{Form, SForm};

impl Analyzer<'_> {
    /// Evaluates a vector and any explicit metadata in the current scope.
    pub(crate) fn analyze_vector(
        &mut self,
        form: &SForm,
        items: &[SForm],
    ) -> Result<Ast, Diagnostic> {
        let vector = Ast::VecLit(self.analyze_seq(items)?);
        self.with_literal_meta(form, vector)
    }

    /// Evaluates a map literal and any explicit metadata in the current scope (#962).
    pub(crate) fn analyze_map(
        &mut self,
        form: &SForm,
        pairs: &[(SForm, SForm)],
    ) -> Result<Ast, Diagnostic> {
        let mut out = Vec::with_capacity(pairs.len());
        for (k, v) in pairs {
            out.push((self.analyze(k, false)?, self.analyze(v, false)?));
        }
        self.with_literal_meta(form, Ast::MapLit(out))
    }

    /// `value`, the vector or map literal of `form`, carrying the explicit
    /// metadata of `form` evaluated in the current scope (#857, #962).
    fn with_literal_meta(&mut self, form: &SForm, value: Ast) -> Result<Ast, Diagnostic> {
        let Form::Meta { meta, .. } = &form.node else {
            return Ok(value);
        };
        let callee = Callee::Prim(Prim::Query(QueryOp::VecWithMeta));
        Ok(Ast::call(
            callee,
            vec![value, self.analyze(meta, false)?],
            Some(form.span),
        ))
    }
}

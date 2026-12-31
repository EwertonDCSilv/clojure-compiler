//! `satisfies?` for native protocols (issue #290).
//!
//! Protocols are compile-time constructs whose methods have numeric ids. A call
//! `(satisfies? P x)` resolves `P` to the id of its first method and lowers to the
//! runtime query `cljn_satisfies(id, x)`, which is true when `x`'s runtime type (or
//! nil) has an implementation of that method, as `extend-type`, `extend-protocol`
//! and inline `defrecord` methods register them. Like the JVM, a protocol is
//! satisfied as a whole: implementing its first method is taken as implementing it.

use crate::analysis::Analyzer;
use crate::ast::{Ast, Callee, Prim, QueryOp};
use crate::primitives::unsupported;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Form, SForm};

impl Analyzer<'_> {
    /// Lowers `(satisfies? Protocol x)`.
    ///
    /// # Errors
    ///
    /// Returns E0100 for a wrong argument count or a first argument that does not
    /// name a protocol with methods; analysis errors of `x` propagate.
    pub(crate) fn analyze_satisfies(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let [protocol, value] = args else {
            return Err(unsupported("satisfies? requer protocolo e valor", span));
        };
        let Form::Symbol(name) = protocol.node.strip_meta() else {
            return Err(unsupported(
                "satisfies?: o primeiro argumento deve nomear um protocolo",
                protocol.span,
            ));
        };
        let Some(&method_id) = self.protocols.get(&name.name) else {
            return Err(unsupported(
                format!("satisfies?: protocolo não resolvido: {}", name.name),
                protocol.span,
            ));
        };
        let value = self.analyze(value, false)?;
        Ok(Ast::call(
            Callee::Prim(Prim::Query(QueryOp::Satisfies)),
            vec![Ast::Int(method_id), value],
            Some(span),
        ))
    }
}

//! Rejects Clojure reader-eval `#=form`.
//!
//! Clojure 1.12.5 `LispReader.EvalReader` evaluates the form after `#=` while
//! reading, so data could run code. The security policy rejects `#=` in every
//! mode (#83): the reader reports E0032 at the prefix and never reads,
//! resolves, or evaluates the form that follows. The runtime readers enforce
//! the same policy (`specs/IO_SPEC.md`).

use crate::Reader;
use clojure_diagnostics::Diagnostic;

impl Reader<'_> {
    /// Rejects the reader-eval prefix `#=` with E0032.
    ///
    /// The caller has consumed `#` at `start` and peeked `=`.
    ///
    /// INVARIANT: only `#=` is consumed and spanned. The following form is
    /// never read, so a malformed form cannot replace E0032 and nothing after
    /// the prefix is resolved or evaluated.
    pub(super) fn reject_reader_eval(&mut self, start: u32) -> Diagnostic {
        self.bump(); // Consume '='.
        self.err(
            "E0032",
            "reader-eval `#=` é rejeitado: nenhum código é avaliado durante a leitura",
            self.span_from(start),
        )
        .with_help("construa o valor com código comum; `#=` é sempre rejeitado por segurança")
    }
}

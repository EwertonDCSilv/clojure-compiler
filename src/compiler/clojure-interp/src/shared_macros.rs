//! Core macros the interpreter expands through the shared expanders of
//! `clojure-expand` (ADR-0029, #1220).
//!
//! The compiled pipeline and the interpreter must expand a core macro to the
//! same form. [`SHARED_MACROS`] lists the macros this interpreter takes from
//! [`clojure_expand::macros`] instead of a copy of its own; the list grows as
//! the interpreter moves onto the shared engine (#1151). The expansion is then
//! evaluated like any other form, so it must use only forms the interpreter
//! evaluates: `case` becomes a `let` of the tested value and a chain of `if`
//! over `=` against quoted constants, ending in the default or in
//! `(throw (ex-info "No matching clause: ..." {}))`.

use crate::{Control, EvalError, Interp};
use clojure_span::Span;
use clojure_syntax::SForm;

/// The core macros expanded by [`Interp::expand_shared`].
pub(crate) const SHARED_MACROS: [&str; 1] = ["case"];

impl Interp {
    /// Expands shared core macro `name` with its operands `args`. Generated
    /// locals come from this interpreter's gensym counter.
    ///
    /// # Errors
    ///
    /// A call the shared expander rejects as malformed, such as `(case)`.
    pub(crate) fn expand_shared(
        &mut self,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<SForm, Control> {
        let counter = self.gensym.clone();
        let mut gensym = |prefix: &str| format!("{prefix}__{}__auto", counter.next());
        clojure_expand::macros::conditional::expand(name, args, span, &mut gensym)
            .ok_or_else(|| Control::Err(EvalError::at(format!("{name}: chamada malformada"), span)))
    }
}

#[cfg(test)]
#[path = "../tests/unit/shared_macros/mod.rs"]
mod tests;

//! Range check for integer literals (issue #733).
//!
//! The reader keeps every integer token that fits an `i64`. The runtime stores
//! integers as 63-bit fixnums, so a value outside `[-2^62, 2^62 - 1]` would change
//! when boxed. [`int_literal`] rejects such a literal with E0114, in evaluated
//! code and in quoted data alike, instead of letting it wrap silently. Full
//! 64-bit longs and BigInt promotion are **Planned** under issue #14.

use crate::ast::Ast;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;

/// Smallest fixnum, `-2^62`. ABI: `FIXNUM_MIN` in runtime/00_types.c.
const FIXNUM_MIN: i64 = -(1 << 62);

/// Largest fixnum, `2^62 - 1`. ABI: `FIXNUM_MAX` in runtime/00_types.c.
const FIXNUM_MAX: i64 = (1 << 62) - 1;

/// Lowers the integer literal `value`, read at `span`, to [`Ast::Int`].
///
/// # Errors
///
/// Returns E0114 at `span` when `value` lies outside the fixnum range.
pub(crate) fn int_literal(value: i64, span: Span) -> Result<Ast, Diagnostic> {
    if (FIXNUM_MIN..=FIXNUM_MAX).contains(&value) {
        return Ok(Ast::Int(value));
    }
    Err(Diagnostic::error(
        "E0114",
        format!("literal inteiro {value} fora da faixa fixnum [{FIXNUM_MIN}, {FIXNUM_MAX}]"),
    )
    .with_span(span)
    .with_help("inteiros de 64 bits completos e BigInt ainda não são suportados (#14)"))
}

#[cfg(test)]
#[path = "../tests/unit/int_literal/mod.rs"]
mod tests;

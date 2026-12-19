//! Lowering of integer literals (issue #733, ADR-0026).
//!
//! The reader keeps every integer token that fits an `i64`. A literal in the
//! 63-bit fixnum range `[-2^62, 2^62 - 1]` becomes [`Ast::Int`]; any other
//! becomes a call of the boxed-Long constructor `__cljn-long-from-halves` with
//! the literal's two 32-bit halves, which are fixnums, in evaluated code and in
//! quoted data alike.
//!
//! INVARIANT: [`Ast::Int`] holds only fixnum-range values, so every codegen site
//! that emits one as an immediate stays correct (ADR-0026 §5).

use crate::ast::{Ast, Callee, Prim, QueryOp};

/// Smallest fixnum, `-2^62`. ABI: `FIXNUM_MIN` in runtime/00_types.c.
const FIXNUM_MIN: i64 = -(1 << 62);

/// Largest fixnum, `2^62 - 1`. ABI: `FIXNUM_MAX` in runtime/00_types.c.
const FIXNUM_MAX: i64 = (1 << 62) - 1;

/// Lowers the integer literal `value` to [`Ast::Int`] when it is a fixnum, or
/// to the `LongFromHalves` call of its signed high and unsigned low 32-bit
/// halves otherwise. ABI: `cljn_long_from_halves` in
/// runtime/20_values_and_functions.c reassembles the halves.
pub(crate) fn int_literal(value: i64) -> Ast {
    if (FIXNUM_MIN..=FIXNUM_MAX).contains(&value) {
        return Ast::Int(value);
    }
    Ast::Call {
        callee: Callee::Prim(Prim::Query(QueryOp::LongFromHalves)),
        args: vec![Ast::Int(value >> 32), Ast::Int(value & 0xFFFF_FFFF)],
    }
}

#[cfg(test)]
#[path = "../tests/unit/int_literal/mod.rs"]
mod tests;

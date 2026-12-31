//! Unit tests for int_literal.rs.

use super::*;
use crate::ast::{Callee, Prim, QueryOp};

/// Whether `ast` is the `LongFromHalves` call of halves `high` and `low`.
fn is_halves(ast: &Ast, high: i64, low: i64) -> bool {
    matches!(
        ast,
        Ast::Call { callee: Callee::Prim(Prim::Query(QueryOp::LongFromHalves)), args, .. }
            if matches!(args.as_slice(), [Ast::Int(h), Ast::Int(l)] if *h == high && *l == low)
    )
}

#[test]
fn the_fixnum_bounds_are_literal_integers() {
    for value in [FIXNUM_MIN, -1, 0, 1, FIXNUM_MAX] {
        assert!(matches!(int_literal(value), Ast::Int(n) if n == value));
    }
}

#[test]
fn values_past_each_fixnum_bound_split_into_signed_and_unsigned_halves() {
    assert!(is_halves(&int_literal(FIXNUM_MAX + 1), 0x4000_0000, 0));
    assert!(is_halves(
        &int_literal(FIXNUM_MIN - 1),
        -0x4000_0001,
        0xFFFF_FFFF
    ));
    assert!(is_halves(&int_literal(i64::MAX), 0x7FFF_FFFF, 0xFFFF_FFFF));
    assert!(is_halves(&int_literal(i64::MIN), -0x8000_0000, 0));
}

//! Unit tests for primitives.rs.

use super::*;

#[test]
fn integer_coercions_resolve_to_their_own_runtime_calls() {
    // `int` always returns a fixnum; `long` may return a boxed Long (#890).
    assert_eq!(prim_of("int"), Some(Prim::IntOf));
    assert_eq!(prim_of("long"), Some(Prim::Query(QueryOp::LongOf)));
    assert_eq!(
        prim_of("unchecked-long"),
        Some(Prim::Query(QueryOp::UncheckedLong))
    );
    assert_eq!(
        prim_of("unchecked-int"),
        Some(Prim::Query(QueryOp::UncheckedInt))
    );
    for name in ["long", "unchecked-long", "unchecked-int"] {
        let prim = prim_of(name).expect(name);
        assert_eq!(prim_value_arity(prim), Some(1), "{name}");
    }
}

#[test]
fn bit_operations_take_an_operation_code_and_two_operands() {
    let bits = prim_of("__cljn-bits").expect("__cljn-bits");
    assert_eq!(bits, Prim::Query(QueryOp::Bits));
    assert!(check_prim_arity(bits, 3, Span::new(0, 0, 0)).is_ok());
    assert!(check_prim_arity(bits, 2, Span::new(0, 0, 0)).is_err());
    assert_eq!(prim_of("bit-or"), None);
}

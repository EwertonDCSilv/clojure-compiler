//! Unit tests for int_literal.rs.

use super::*;

fn span() -> Span {
    Span::new(0, 3, 9)
}

#[test]
fn the_fixnum_bounds_are_literal_integers() {
    for value in [FIXNUM_MIN, -1, 0, 1, FIXNUM_MAX] {
        assert!(matches!(int_literal(value, span()), Ok(Ast::Int(n)) if n == value));
    }
}

#[test]
fn values_one_past_each_bound_are_e0114_at_the_literal() {
    for value in [FIXNUM_MIN - 1, FIXNUM_MAX + 1, i64::MIN, i64::MAX] {
        let diagnostic = int_literal(value, span()).unwrap_err();
        assert_eq!(diagnostic.code, "E0114");
        assert!(diagnostic.message.contains(&value.to_string()));
        assert_eq!(diagnostic.span, Some(span()));
    }
}

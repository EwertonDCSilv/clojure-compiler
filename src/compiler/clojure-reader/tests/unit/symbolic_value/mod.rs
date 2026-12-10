//! Unit tests for symbolic_value.rs.

use super::*;

#[test]
fn maps_the_three_documented_names() {
    assert_eq!(symbolic_value("Inf"), Some(f64::INFINITY));
    assert_eq!(symbolic_value("-Inf"), Some(f64::NEG_INFINITY));
    assert!(symbolic_value("NaN").is_some_and(f64::is_nan));
}

#[test]
fn rejects_other_spellings() {
    for name in ["inf", "INF", "+Inf", "nan", "Infinity", "foo/Inf", ""] {
        assert_eq!(symbolic_value(name), None, "{name:?}");
    }
}

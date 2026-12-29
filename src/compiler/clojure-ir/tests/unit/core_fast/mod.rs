//! Unit tests of the compiled-core fast-path table [`CoreFastOp`] (#1455):
//! lookup by linkage name and arity, and which operations never call.

use super::CoreFastOp;

#[test]
fn every_operation_is_found_by_its_linkage_name_and_arity() {
    for op in CoreFastOp::ALL {
        let name = format!("clojure_core__{}", op.core_name());
        assert_eq!(CoreFastOp::of(&name, op.arity()), Some(op), "{name}");
        assert_eq!(CoreFastOp::of(&name, op.arity() + 1), None, "{name}");
    }
}

#[test]
fn other_functions_and_namespaces_have_no_fast_path() {
    assert_eq!(CoreFastOp::of("clojure_core__bit-and", 3), None);
    assert_eq!(CoreFastOp::of("user__bit-and", 2), None);
    assert_eq!(CoreFastOp::of("clojure_core__inc", 1), None);
    assert_eq!(CoreFastOp::of("bit-and", 2), None);
}

#[test]
fn only_the_constant_tests_are_pure() {
    let pure: Vec<_> = CoreFastOp::ALL
        .into_iter()
        .filter(|op| op.is_pure())
        .collect();
    assert_eq!(
        pure,
        [CoreFastOp::IsSome, CoreFastOp::IsTrue, CoreFastOp::IsFalse]
    );
}

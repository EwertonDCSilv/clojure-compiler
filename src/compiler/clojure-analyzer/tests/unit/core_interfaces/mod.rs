//! Unit tests for core_interfaces.rs.

use super::*;

#[test]
fn interfaces_are_named_with_or_without_their_package() {
    assert_eq!(interface("clojure.lang.Counted"), Some("Counted"));
    assert_eq!(interface("ILookup"), Some("ILookup"));
    assert_eq!(interface("java.lang.Object"), Some("Object"));
    assert_eq!(interface("Object"), Some("Object"));
    assert_eq!(interface("clojure.lang.IPersistentCollection"), None);
    assert_eq!(interface("java.lang.Runnable"), None);
    assert_eq!(interface("clojure.lang.Fn"), Some("Fn"));
    assert_eq!(capability("Fn", "invoke", 1), None);
}

#[test]
fn each_method_arity_has_its_capability() {
    assert_eq!(capability("Counted", "count", 1), Some("-count"));
    assert_eq!(capability("ILookup", "valAt", 2), Some("-lookup"));
    assert_eq!(capability("ILookup", "valAt", 3), Some("-lookup-not-found"));
    assert_eq!(capability("Indexed", "nth", 3), Some("-nth-not-found"));
    assert_eq!(capability("Object", "toString", 1), Some(TO_STRING_METHOD));
    assert_eq!(capability("Object", "equals", 2), Some("-equals"));
}

#[test]
fn invoke_takes_every_jvm_arity_and_other_arities_are_rejected() {
    assert_eq!(capability("IFn", "invoke", 1), Some("-invoke"));
    assert_eq!(capability("IFn", "invoke", 21), Some("-invoke"));
    assert_eq!(capability("IFn", "invoke", 22), None);
    assert_eq!(capability("IFn", "invoke", 0), None);
    assert_eq!(capability("Counted", "count", 2), None);
    assert_eq!(capability("Counted", "size", 1), None);
}

#[test]
fn capabilities_have_the_runtime_ids_and_program_methods_none() {
    assert_eq!(capability_id("-assoc"), Some(-1));
    assert_eq!(capability_id(TO_STRING_METHOD), Some(-4));
    assert_eq!(capability_id("-count"), Some(-5));
    assert_eq!(capability_id(META), Some(-15));
    assert_eq!(capability_id(WITH_META), Some(-16));
    assert_eq!(capability_id("count"), None);
    let ids: std::collections::HashSet<i64> = IDS.iter().map(|&(_, id)| id).collect();
    assert_eq!(ids.len(), IDS.len(), "IDs are distinct");
}

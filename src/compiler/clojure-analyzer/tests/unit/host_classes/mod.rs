//! Unit tests for host_classes.rs.

use super::*;

/// The compiled core, whose host functions must cover the registry.
const CORE: &str = include_str!("../../../../clojure-native-cli/src/core_compiled.clj");

#[test]
fn string_resolves_by_short_and_qualified_name_only() {
    assert_eq!(
        find_class("String").map(|c| c.name),
        Some("java.lang.String")
    );
    assert_eq!(
        find_class("java.lang.String").map(|c| c.short_name()),
        Some("String")
    );
    assert!(find_class("StringBuffer").is_none());
    assert!(find_class("java.util.String").is_none());
}

#[test]
fn string_builder_is_registered_with_both_constructors() {
    let class = find_class("StringBuilder").expect("StringBuilder registered");
    assert_eq!(class.name, "java.lang.StringBuilder");
    assert_eq!(class.constructors, &[0, 1]);
    assert!(find_class("java.lang.StringBuilder").is_some());
}

#[test]
fn instance_methods_are_matched_by_name_and_arity() {
    assert!(has_instance_method("length", 0));
    assert!(has_instance_method("substring", 2));
    assert!(!has_instance_method("length", 1));
    assert!(has_instance_method("append", 1));
    assert!(has_instance_method("toString", 0));
    assert!(!has_instance_method("append", 2));
    assert!(!has_instance_method("reverse", 0));
    assert_eq!(member_function("charAt", 1), "__cljn-host-charAt-1");
}

#[test]
fn every_registered_member_has_a_compiled_core_function() {
    for class in REGISTRY {
        for (method, arity) in class.methods {
            let definition = format!("(defn {}\n", member_function(method, *arity));
            assert!(CORE.contains(&definition), "missing {definition}");
        }
        for arity in class.constructors {
            let definition = format!("(defn __cljn-host-new-{}-{arity}\n", class.short_name());
            assert!(CORE.contains(&definition), "missing {definition}");
        }
    }
}

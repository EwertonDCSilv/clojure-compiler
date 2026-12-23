//! Unit tests for core_names.rs.

use super::*;

fn name(ns: Option<&str>, local: &str) -> Name {
    Name {
        ns: ns.map(str::to_owned),
        name: local.to_owned(),
    }
}

#[test]
fn unqualified_and_core_qualified_names_spell_the_same_builtin() {
    assert_eq!(builtin_name(&name(None, "let")), Some("let"));
    assert_eq!(
        builtin_name(&name(Some("clojure.core"), "let")),
        Some("let")
    );
    assert!(names_form(&name(Some("clojure.core"), "defn"), "defn"));
    assert!(names_form(&name(None, "defn"), "defn"));
}

#[test]
fn other_namespaces_and_other_names_are_not_builtins() {
    assert_eq!(builtin_name(&name(Some("other.ns"), "let")), None);
    assert_eq!(builtin_name(&name(Some("clojure.core.async"), "go")), None);
    assert!(!names_form(&name(Some("clojure.core"), "def"), "defn"));
    assert!(!is_core(None));
    assert!(!is_core(Some("clojure.corex")));
}

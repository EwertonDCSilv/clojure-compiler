//! Unit tests for the build-time exception class table.

use super::{depth, is_a, resolve_class};

#[test]
fn classes_resolve_by_short_and_full_name_only_when_known() {
    assert_eq!(resolve_class("Exception"), Some("java.lang.Exception"));
    assert_eq!(
        resolve_class("java.lang.Exception"),
        Some("java.lang.Exception")
    );
    assert_eq!(
        resolve_class("ExceptionInfo"),
        Some("clojure.lang.ExceptionInfo")
    );
    assert_eq!(resolve_class("Throwable"), Some("java.lang.Throwable"));
    assert_eq!(resolve_class("NoSuchThing"), None);
    assert_eq!(resolve_class("lang.Exception"), None);
}

#[test]
fn a_class_is_a_subclass_of_each_of_its_ancestors_and_of_no_sibling() {
    let nfe = "java.lang.NumberFormatException";
    for ancestor in [
        nfe,
        "java.lang.IllegalArgumentException",
        "java.lang.RuntimeException",
        "java.lang.Exception",
        "java.lang.Throwable",
    ] {
        assert!(is_a(nfe, ancestor), "{ancestor}");
    }
    assert!(!is_a(nfe, "java.lang.IllegalStateException"));
    assert!(!is_a("java.lang.AssertionError", "java.lang.Exception"));
    assert!(!is_a("java.lang.Throwable", "java.lang.Exception"));
}

#[test]
fn the_depth_of_a_class_counts_its_ancestors() {
    assert_eq!(depth("java.lang.Throwable"), 0);
    assert_eq!(depth("java.lang.Exception"), 1);
    assert_eq!(depth("java.lang.NumberFormatException"), 4);
}

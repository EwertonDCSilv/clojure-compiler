//! Unit tests for the build-time exception class table.

use super::{depth, is_a, resolve_class};
use clojure_value::Value;

#[test]
fn classes_resolve_by_short_and_full_name_only_when_known() {
    assert_eq!(resolve_class("Exception"), Some("java.lang.Exception"));
    assert_eq!(
        resolve_class("java.lang.Exception"),
        Some("java.lang.Exception")
    );
    assert_eq!(
        resolve_class("clojure.lang.ExceptionInfo"),
        Some("clojure.lang.ExceptionInfo")
    );
    assert_eq!(
        resolve_class("ExceptionInfo"),
        None,
        "clojure.lang needs an import"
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

#[test]
fn the_registry_s_throwables_resolve_with_their_hierarchy() {
    assert_eq!(
        resolve_class("clojure.lang.ArityException"),
        Some("clojure.lang.ArityException")
    );
    assert_eq!(resolve_class("ThreadDeath"), Some("java.lang.ThreadDeath"));
    assert_eq!(
        resolve_class("IOException"),
        None,
        "java.io needs an import"
    );
    assert!(is_a("java.io.EOFException", "java.io.IOException"));
    assert!(is_a("java.lang.StackOverflowError", "java.lang.Error"));
}

#[test]
fn a_cause_alone_gives_its_description_as_the_message() {
    let cause = super::exception(
        "java.lang.RuntimeException",
        Some("boom"),
        Value::Nil,
        Value::Nil,
    );
    let Value::Exception(wrapped) = super::construct("java.lang.Exception", &[cause]).unwrap()
    else {
        panic!("not an exception");
    };
    assert_eq!(
        wrapped.message.as_deref(),
        Some("java.lang.RuntimeException: boom")
    );
    assert!(matches!(wrapped.cause, Value::Exception(_)));
}

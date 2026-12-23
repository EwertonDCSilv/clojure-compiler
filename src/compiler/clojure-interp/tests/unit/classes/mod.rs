//! Unit tests for expansion_state/classes.rs.

use super::*;
use std::rc::Rc;

#[test]
fn java_lang_classes_resolve_by_their_simple_names() {
    assert_eq!(instance("String", &Value::str("a")), Some(true));
    assert_eq!(instance("java.lang.Number", &Value::Float(1.5)), Some(true));
    assert_eq!(instance("Long", &Value::Float(1.5)), Some(false));
    assert_eq!(instance("Keyword", &Value::Nil), None);
    assert!(known("Object") && known("clojure.lang.Keyword"));
    assert!(!known("java.lang.Thread"));
}

#[test]
fn collection_interfaces_match_their_values() {
    let vector = Value::Vector(Rc::new(vec![]));
    assert_eq!(instance("clojure.lang.Sequential", &vector), Some(true));
    assert_eq!(instance("clojure.lang.ISeq", &vector), Some(false));
    assert_eq!(
        instance("java.util.Collection", &Value::Map(Rc::new(vec![]))),
        Some(false)
    );
    assert_eq!(instance("clojure.lang.IFn", &vector), Some(true));
    assert_eq!(instance("clojure.lang.IObj", &Value::Int(1)), Some(false));
}

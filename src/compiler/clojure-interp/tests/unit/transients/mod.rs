//! Unit tests for transients.rs.

use super::*;
use clojure_value::{HostObject, PVec};
use std::rc::Rc;

/// A host object of class `class` holding `coll` as an editable transient.
fn transient_of(class: &str, coll: Value) -> Value {
    Value::Host(Rc::new(HostObject::new(
        class,
        vec![coll, Value::Bool(true)],
    )))
}

#[test]
fn a_transient_holds_its_collection() {
    let coll = Value::Vector(PVec::from_iter([Value::Int(1)]));
    let t = transient_of(TRANSIENT_CLASSES[0], coll.clone());
    assert_eq!(held(&t), Some(coll));
}

#[test]
fn every_transient_class_is_read_through() {
    for class in TRANSIENT_CLASSES {
        assert_eq!(held(&transient_of(class, Value::Nil)), Some(Value::Nil));
    }
}

#[test]
fn other_host_objects_and_collections_are_no_transients() {
    let queue = transient_of("clojure.lang.PersistentQueue", Value::Nil);
    assert_eq!(held(&queue), None);
    assert_eq!(held(&Value::Vector(PVec::new())), None);
    assert_eq!(held(&Value::Nil), None);
}

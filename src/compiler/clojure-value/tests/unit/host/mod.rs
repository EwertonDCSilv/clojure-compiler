//! Unit tests for host.rs.

use super::*;
use std::rc::Rc;

#[test]
fn a_slot_reads_its_field_and_none_past_the_last() {
    let object = HostObject::new("clojure.lang.Reduced", vec![Value::Int(7)]);
    assert!(matches!(object.slot(0), Some(Value::Int(7))));
    assert!(object.slot(1).is_none());
    assert_eq!(object.class, "clojure.lang.Reduced");
}

#[test]
fn a_replaced_slot_is_seen_by_every_holder() {
    let object = Rc::new(HostObject::new("Channel", vec![Value::Nil]));
    let holder = Rc::clone(&object);
    assert!(object.set_slot(0, Value::Bool(true)));
    assert!(matches!(holder.slot(0), Some(Value::Bool(true))));
}

#[test]
fn replacing_a_missing_slot_changes_nothing() {
    let object = HostObject::new("Channel", vec![Value::Int(1)]);
    assert!(!object.set_slot(3, Value::Nil));
    assert!(matches!(object.slot(0), Some(Value::Int(1))));
    assert!(object.slot(3).is_none());
}

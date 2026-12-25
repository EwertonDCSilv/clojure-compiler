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

#[test]
fn a_uri_prints_its_text() {
    let uri = HostObject::new("java.net.URI", vec![Value::str("http://a.com")]);
    let mut text = String::new();
    write_host(&mut text, &uri, false);
    assert_eq!(text, "http://a.com");
    let mut printed = String::new();
    write_host(&mut printed, &uri, true);
    assert_eq!(printed, "#object[java.net.URI \"http://a.com\"]");
}

#[test]
fn an_instant_prints_its_iso_text() {
    let text = "2024-01-02T03:04:05.678Z";
    let instant = HostObject::new(
        "java.time.Instant",
        vec![Value::str(text), Value::Int(1_704_164_645_678)],
    );
    let mut printed = String::new();
    write_host(&mut printed, &instant, true);
    assert_eq!(printed, format!("#object[java.time.Instant \"{text}\"]"));
}

#[test]
fn another_host_object_prints_its_class() {
    for object in [
        HostObject::new("clojure.lang.Reduced", vec![Value::str("x")]),
        HostObject::new("java.net.URI", vec![Value::Int(1)]),
    ] {
        let mut printed = String::new();
        write_host(&mut printed, &object, false);
        assert_eq!(printed, format!("#object[{}]", object.class));
    }
}

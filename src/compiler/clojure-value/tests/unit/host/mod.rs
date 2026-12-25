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
    assert_eq!(
        printed(uri),
        (
            "#object[java.net.URI \"http://a.com\"]".to_string(),
            "http://a.com".to_string()
        )
    );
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
        HostObject::new("java.lang.Runtime", vec![Value::Int(1)]),
    ] {
        let class = object.class.clone();
        let form = format!("#object[{class}]");
        assert_eq!(printed(object), (form.clone(), form));
    }
}

/// `pr` and `str` of `object`; `print` writes the `pr` form.
fn printed(object: HostObject) -> (String, String) {
    let (mut readable, mut shown) = (String::new(), String::new());
    write_host(&mut readable, &object, true);
    write_host(&mut shown, &object, false);
    assert_eq!(readable, shown, "print and pr agree outside strings");
    (readable, host_str(&object))
}

#[test]
fn dates_timestamps_and_uuids_print_as_their_literals() {
    let date = HostObject::new("java.util.Date", vec![Value::Int(0)]);
    assert_eq!(
        printed(date),
        (
            "#inst \"1970-01-01T00:00:00.000-00:00\"".to_string(),
            "Thu Jan 01 00:00:00 UTC 1970".to_string()
        )
    );
    let stamp = HostObject::new(
        "java.sql.Timestamp",
        vec![Value::Int(1123), Value::Int(123_000_000)],
    );
    assert_eq!(
        printed(stamp).0,
        "#inst \"1970-01-01T00:00:01.123000000-00:00\""
    );
    let text = "550e8400-e29b-41d4-a716-446655440000";
    let uuid = HostObject::new("java.util.UUID", vec![Value::str(text)]);
    assert_eq!(
        printed(uuid),
        (format!("#uuid \"{text}\""), text.to_string())
    );
}

#[test]
fn reader_values_print_their_reader_syntax_and_their_class_for_str() {
    let form = Value::Vector([Value::Int(1)].into_iter().collect());
    let conditional = |splicing| {
        HostObject::new(
            "clojure.lang.ReaderConditional",
            vec![form.clone(), Value::Bool(splicing)],
        )
    };
    assert_eq!(printed(conditional(false)).0, "#?[1]");
    assert_eq!(
        printed(conditional(true)),
        (
            "#?@[1]".to_string(),
            "clojure.lang.ReaderConditional".to_string()
        )
    );
    let tagged = HostObject::new(
        "clojure.lang.TaggedLiteral",
        vec![
            Value::symbol(clojure_syntax::Name::simple("foo")),
            form.clone(),
        ],
    );
    assert_eq!(
        printed(tagged),
        (
            "#foo [1]".to_string(),
            "clojure.lang.TaggedLiteral".to_string()
        )
    );
}

#[test]
fn an_atomic_prints_its_value_in_the_object_form() {
    let atomic = HostObject::new(
        "java.util.concurrent.atomic.AtomicLong",
        vec![Value::Int(2)],
    );
    assert_eq!(
        printed(atomic),
        (
            "#object[java.util.concurrent.atomic.AtomicLong \"2\"]".to_string(),
            "2".to_string()
        )
    );
}

#[test]
fn value_classes_compare_and_hash_by_their_slots() {
    let date = |millis| Rc::new(HostObject::new("java.util.Date", vec![Value::Int(millis)]));
    assert!(host_eq(&date(5), &date(5)));
    assert!(!host_eq(&date(5), &date(6)));
    assert_eq!(host_hash(&date(5)), host_hash(&date(5)));
    let reduced = |n| Rc::new(HostObject::new("clojure.lang.Reduced", vec![Value::Int(n)]));
    let one = reduced(1);
    assert!(host_eq(&one, &one));
    assert!(!host_eq(&reduced(1), &reduced(1)));
    assert_eq!(host_hash(&reduced(1)), None);
    let uuid = |text| Rc::new(HostObject::new("java.util.UUID", vec![Value::str(text)]));
    assert!(host_eq(&uuid("a"), &uuid("a")));
    assert!(!host_eq(&uuid("a"), &date(5)));
}

#[test]
fn an_object_and_a_queue_print_their_class_name() {
    for class in ["java.lang.Object", "clojure.lang.PersistentQueue"] {
        assert_eq!(
            printed(HostObject::new(class, vec![Value::Nil])),
            (format!("#object[{class} \"{class}\"]"), class.to_string())
        );
    }
}

#[test]
fn boxed_numbers_equal_hash_and_print_as_their_integer() {
    let byte = Value::Host(Rc::new(HostObject::new(
        "java.lang.Byte",
        vec![Value::Int(-128)],
    )));
    let big = Value::Host(Rc::new(HostObject::new(
        "java.math.BigInteger",
        vec![Value::BigInt(1 << 70)],
    )));
    let one = Value::Host(Rc::new(HostObject::new(
        "java.math.BigInteger",
        vec![Value::BigInt(1)],
    )));
    assert_eq!(byte, Value::Int(-128));
    assert_eq!(Value::Int(-128), byte);
    assert_eq!(one, Value::Int(1));
    assert_eq!(one, Value::BigInt(1));
    assert_ne!(one, byte);
    assert_eq!(crate::hasheq(&one), crate::hasheq(&Value::Int(1)));
    assert_eq!(crate::pr_str(&byte), "-128");
    assert_eq!(crate::pr_str(&big), "1180591620717411303424");
    assert_eq!(crate::str_text(&one), "1");
    let reduced = Value::Host(Rc::new(HostObject::new(
        "clojure.lang.Reduced",
        vec![Value::Int(1)],
    )));
    assert_ne!(reduced, Value::Int(1));
}

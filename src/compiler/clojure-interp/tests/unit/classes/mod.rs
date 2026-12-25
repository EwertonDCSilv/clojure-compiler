//! Unit tests for expansion_state/classes.rs.

use super::*;

#[test]
fn java_lang_classes_resolve_by_their_simple_names() {
    assert_eq!(instance("String", &Value::str("a")), Some(true));
    assert_eq!(instance("java.lang.Number", &Value::Float(1.5)), Some(true));
    assert_eq!(instance("Long", &Value::Float(1.5)), Some(false));
    assert_eq!(instance("Keyword", &Value::Nil), None);
    assert!(known("Object") && known("clojure.lang.Keyword"));
    // A registered host class is known, as on the JVM; an unregistered one
    // is not (#1247).
    assert!(known("java.lang.Thread"));
    assert!(!known("java.lang.ProcessBuilder"));
}

#[test]
fn collection_interfaces_match_their_values() {
    let vector = Value::Vector(clojure_value::PVec::from(vec![]));
    assert_eq!(instance("clojure.lang.Sequential", &vector), Some(true));
    assert_eq!(instance("clojure.lang.ISeq", &vector), Some(false));
    assert_eq!(
        instance(
            "java.util.Collection",
            &Value::Map(clojure_value::PMap::from_pairs(vec![]))
        ),
        Some(false)
    );
    assert_eq!(instance("clojure.lang.IFn", &vector), Some(true));
    assert_eq!(instance("clojure.lang.IObj", &Value::Int(1)), Some(false));
}

#[test]
fn an_exception_extension_is_more_specific_than_its_ancestors() {
    assert_eq!(extension_depth("Throwable"), 0);
    assert_eq!(extension_depth("Exception"), 1);
    assert_eq!(extension_depth("java.lang.IllegalArgumentException"), 3);
    assert!(extension_depth("NumberFormatException") > extension_depth("RuntimeException"));
    assert_eq!(extension_depth("String"), 0);
    assert_eq!(extension_depth("NoSuchClass"), 0);
}

#[test]
fn a_host_object_is_an_instance_of_the_registered_classes_it_inherits() {
    let channel = Value::Host(std::rc::Rc::new(clojure_value::HostObject::new(
        "clojure.core.async.impl.channels.ManyToManyChannel",
        vec![],
    )));
    let read_port = "clojure.core.async.impl.protocols.ReadPort";
    assert_eq!(instance(read_port, &channel), Some(true));
    assert_eq!(
        instance("clojure.core.async.impl.protocols.WritePort", &channel),
        Some(true)
    );
    assert_eq!(instance(read_port, &Value::Int(1)), Some(false));
    assert_eq!(instance("a.Unregistered", &channel), None);
}

#[test]
fn class_isa_follows_the_registry_superclasses_and_object() {
    // `isa?` of class name symbols in the interpreter (#1272).
    assert!(class_isa("java.lang.Long", "java.lang.Long"));
    assert!(class_isa(
        "java.lang.IllegalArgumentException",
        "java.lang.RuntimeException"
    ));
    assert!(class_isa("java.lang.Long", "java.lang.Object"));
    assert!(!class_isa(
        "java.lang.RuntimeException",
        "java.lang.IllegalArgumentException"
    ));
    assert!(!class_isa("app.Unknown", "java.lang.Object"));
}

#[test]
fn class_isa_follows_the_runtime_parent_table() {
    // Superclasses and interfaces from the runtime's table (#1305).
    assert!(class_isa("java.lang.Long", "java.lang.Number"));
    assert!(class_isa(
        "clojure.lang.PersistentVector",
        "clojure.lang.IPersistentVector"
    ));
    assert!(class_isa("java.lang.String", "java.lang.CharSequence"));
    assert!(!class_isa("java.lang.Number", "java.lang.Long"));
    assert!(!class_isa("java.lang.String", "java.lang.Number"));
}

#[test]
fn a_reduced_value_is_an_ideref() {
    let reduced = Value::Host(std::rc::Rc::new(clojure_value::HostObject::new(
        "clojure.lang.Reduced",
        vec![Value::Int(1)],
    )));
    assert_eq!(instance("clojure.lang.IDeref", &reduced), Some(true));
    let other = Value::Host(std::rc::Rc::new(clojure_value::HostObject::new(
        "java.util.UUID",
        vec![],
    )));
    assert_eq!(instance("clojure.lang.IDeref", &other), Some(false));
}

#[test]
fn delays_and_lazy_seqs_are_ipending() {
    let lazy = Value::LazySeq(clojure_value::LazySeq::new(Value::Nil));
    assert_eq!(instance("clojure.lang.IPending", &lazy), Some(true));
    assert_eq!(
        instance("clojure.lang.IPending", &Value::Int(1)),
        Some(false)
    );
}

#[test]
fn no_value_is_a_struct_map_or_an_agent() {
    let map = Value::Map(Default::default());
    for class in ["clojure.lang.PersistentStructMap", "clojure.lang.Agent"] {
        assert_eq!(instance(class, &map), Some(false), "{class}");
    }
}

#[test]
fn an_array_class_is_its_binary_name() {
    let longs = Value::Host(std::rc::Rc::new(clojure_value::HostObject::new(
        "[J",
        vec![Value::Vector(Default::default())],
    )));
    assert_eq!(instance("[J", &longs), Some(true));
    assert_ne!(instance("[B", &longs), Some(true));
}

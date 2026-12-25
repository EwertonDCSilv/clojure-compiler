//! Unit tests for class_codes.rs: the runtime's `__cljn-class-code`
//! primitive (#1359).

use super::*;
use std::rc::Rc;

fn code(value: Value) -> String {
    clojure_value::pr_str(&class_code(&value))
}

fn host(class: &str, slot: Value) -> Value {
    Value::Host(Rc::new(clojure_value::HostObject::new(class, vec![slot])))
}

#[test]
fn values_get_the_runtime_codes_of_their_classes() {
    assert_eq!(code(Value::Int(1)), "1000");
    assert_eq!(code(Value::str("s")), "1001");
    assert_eq!(code(Value::Nil), "1010");
    assert_eq!(code(Value::Bool(true)), "1011");
    assert_eq!(code(Value::BigInt(1)), "1021");
    assert_eq!(code(Value::Float(1.5)), "1028");
    assert_eq!(code(Value::Char('a')), "1026");
}

#[test]
fn boxed_numbers_get_their_codes_and_other_hosts_their_class_symbol() {
    assert_eq!(code(host("java.lang.Byte", Value::Int(1))), "1019");
    assert_eq!(code(host("java.math.BigInteger", Value::BigInt(1))), "1022");
    assert_eq!(
        code(host("java.util.UUID", Value::str("u"))),
        "java.util.UUID"
    );
}

//! Unit tests for exception.rs.

use super::*;
use crate::{pr_str, print_str};
use clojure_syntax::Name;

/// An exception of `class` with `message`, the `data` map and no cause.
fn thrown(class: &str, message: Option<&str>, data: Value) -> Rc<Thrown> {
    Rc::new(Thrown {
        class: class.into(),
        message: message.map(Into::into),
        data,
        cause: Value::Nil,
    })
}

/// The data map `{:k 1}`.
fn data() -> Value {
    Value::Map(crate::PMap::from_pairs(vec![(
        Value::keyword(Name::simple("k")),
        Value::Int(1),
    )]))
}

#[test]
fn describe_prints_the_class_message_and_ex_info_data() {
    let plain = thrown("java.lang.Exception", Some("boom"), Value::Nil);
    assert_eq!(plain.describe(), "java.lang.Exception: boom");
    let bare = thrown("java.lang.RuntimeException", None, Value::Nil);
    assert_eq!(bare.describe(), "java.lang.RuntimeException");
    let info = thrown("clojure.lang.ExceptionInfo", Some("bad"), data());
    assert_eq!(info.describe(), "clojure.lang.ExceptionInfo: bad {:k 1}");
}

#[test]
fn exceptions_print_as_error_tags_and_equal_only_themselves() {
    let e = thrown("java.lang.Exception", Some("x \"q\""), Value::Nil);
    let value = Value::Exception(e.clone());
    assert_eq!(
        pr_str(&value),
        "#error \"java.lang.Exception: x \\\"q\\\"\""
    );
    assert_eq!(print_str(&value), "java.lang.Exception: x \"q\"");
    assert_eq!(value.type_name(), "exception");
    assert_eq!(value, Value::Exception(e));
    let twin = thrown("java.lang.Exception", Some("x \"q\""), Value::Nil);
    assert_ne!(value, Value::Exception(twin));
}

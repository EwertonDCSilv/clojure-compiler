//! Unit tests for print.rs: the printed texts of values and the print hook
//! that a program's `print-method` supplies (#1357).

use super::*;
use crate::{HostObject, PVec};
use std::rc::Rc;

fn uuid() -> Value {
    Value::Host(Rc::new(HostObject::new(
        "java.util.UUID",
        vec![Value::str("u-1")],
    )))
}

/// A hook that prints UUIDs as `#id[text]` and declines every other value.
fn uuid_hook(v: &Value) -> Option<String> {
    match v {
        Value::Host(object) if object.class == "java.util.UUID" => {
            Some(format!("#id[{}]", host::host_str(object)))
        }
        _ => None,
    }
}

#[test]
fn the_hook_prints_the_top_level_value_and_nested_ones() {
    let nested = Value::Vector(PVec::from(vec![uuid(), Value::Int(1), Value::str("s")]));
    assert_eq!(pr_str_with(&uuid(), &mut uuid_hook), "#id[u-1]");
    assert_eq!(pr_str_with(&nested, &mut uuid_hook), "[#id[u-1] 1 \"s\"]");
    assert_eq!(print_str_with(&nested, &mut uuid_hook), "[#id[u-1] 1 s]");
}

#[test]
fn str_keeps_the_top_level_to_string_and_hooks_the_elements() {
    let nested = Value::Vector(PVec::from(vec![uuid()]));
    assert_eq!(str_text_with(&uuid(), &mut uuid_hook), "u-1");
    assert_eq!(str_text_with(&nested, &mut uuid_hook), "[#id[u-1]]");
    assert_eq!(str_text_with(&Value::str("x"), &mut uuid_hook), "x");
}

#[test]
fn a_declining_hook_prints_natively() {
    let nested = Value::Vector(PVec::from(vec![uuid(), Value::Char('a')]));
    let mut decline = |_: &Value| None;
    assert_eq!(pr_str_with(&nested, &mut decline), pr_str(&nested));
    assert_eq!(pr_str(&nested), "[#uuid \"u-1\" \\a]");
    assert_eq!(str_text(&nested), "[#uuid \"u-1\" \\a]");
}

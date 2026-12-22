//! Unit tests for meta.rs.

use super::*;
use crate::{pr_str, Value};
use clojure_syntax::Name;
use std::cell::RefCell;
use std::rc::Rc;

fn map(key: &str) -> Value {
    Value::Map(Rc::new(vec![(
        Value::keyword(Name::simple(key)),
        Value::Bool(true),
    )]))
}

fn vector() -> Value {
    Value::Vector(Rc::new(vec![Value::Int(1), Value::Int(2)]))
}

#[test]
fn metadata_wraps_symbols_and_collections_without_changing_them() {
    let tagged = vector().with_meta(map("a")).unwrap();
    assert!(matches!(tagged, Value::Meta(_)));
    assert_eq!(tagged, vector());
    assert_eq!(tagged.meta(), map("a"));
    assert_eq!(pr_str(&tagged), "[1 2]");
    assert_eq!(tagged.type_name(), "vector");
    let retagged = tagged.with_meta(map("b")).unwrap();
    assert_eq!(retagged.meta(), map("b"));
    assert!(matches!(retagged.unmeta(), Value::Vector(_)));
    let symbol = Value::symbol(Name::simple("s"))
        .with_meta(map("m"))
        .unwrap();
    assert_eq!(symbol.meta(), map("m"));
}

#[test]
fn nil_metadata_and_other_values_stay_plain() {
    let tagged = vector().with_meta(map("a")).unwrap();
    assert!(matches!(
        tagged.with_meta(Value::Nil).unwrap(),
        Value::Vector(_)
    ));
    assert!(matches!(
        Value::Int(3).with_meta(map("a")).unwrap(),
        Value::Int(3)
    ));
    assert_eq!(Value::Int(3).meta(), Value::Nil);
    assert!(vector().with_meta(Value::Int(1)).is_err());
}

#[test]
fn arguments_lose_metadata_only_when_one_carries_it() {
    let plain = [Value::Int(1), vector()];
    assert!(unmeta_all(&plain).is_none());
    let tagged = [Value::Int(1), vector().with_meta(map("a")).unwrap()];
    let stripped = unmeta_all(&tagged).unwrap();
    assert!(matches!(stripped[1], Value::Vector(_)));
}

#[test]
fn atoms_are_equal_only_to_themselves() {
    let cell = Rc::new(RefCell::new(Value::Int(1)));
    let atom = Value::Atom(cell.clone());
    assert_eq!(atom, Value::Atom(cell));
    assert_ne!(atom, Value::Atom(Rc::new(RefCell::new(Value::Int(1)))));
    assert_eq!(pr_str(&atom), "#<atom 1>");
    assert_eq!(atom.type_name(), "atom");
}

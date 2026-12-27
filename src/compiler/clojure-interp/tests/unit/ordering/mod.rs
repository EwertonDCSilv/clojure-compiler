//! Unit tests for primitives/ordering.rs: `compare` against Clojure/JVM 1.12.5.

use super::*;

fn s(text: &str) -> Value {
    Value::str(text)
}

fn kw(ns: Option<&str>, name: &str) -> Value {
    Value::keyword(Name {
        ns: ns.map(str::to_owned),
        name: name.to_owned(),
    })
}

fn vector(items: &[i64]) -> Value {
    Value::Vector(
        items
            .iter()
            .map(|n| Value::Int(*n))
            .collect::<clojure_value::PVec>(),
    )
}

fn cmp(a: &Value, b: &Value) -> i64 {
    compare_values(a, b).expect("comparable")
}

#[test]
fn numbers_give_the_sign_and_nan_compares_equal() {
    assert_eq!(cmp(&Value::Int(1), &Value::Int(2)), -1);
    assert_eq!(cmp(&Value::Float(3.5), &Value::Int(1)), 1);
    assert_eq!(cmp(&Value::BigInt(7), &Value::Int(7)), 0);
    assert_eq!(cmp(&Value::Float(f64::NAN), &Value::Int(1)), 0);
}

#[test]
fn nil_sorts_before_every_value() {
    assert_eq!(cmp(&Value::Nil, &Value::Int(1)), -1);
    assert_eq!(cmp(&s("a"), &Value::Nil), 1);
    assert_eq!(cmp(&Value::Nil, &Value::Nil), 0);
}

#[test]
fn strings_return_the_compare_to_value() {
    assert_eq!(cmp(&s("a"), &s("c")), -2);
    assert_eq!(cmp(&s("abc"), &s("ab")), 1);
    assert_eq!(cmp(&s("ab"), &s("abcd")), -2);
    assert_eq!(cmp(&s("é"), &s("e")), 132);
    assert_eq!(cmp(&s(""), &s("xyz")), -3);
    assert_eq!(cmp(&s("same"), &s("same")), 0);
}

#[test]
fn strings_count_utf16_code_units() {
    // U+1F600 is two UTF-16 code units, so it is longer than one char.
    assert_eq!(cmp(&s("\u{1F600}"), &s("")), 2);
    assert_eq!(cmp(&s("\u{1F600}"), &s("\u{FFFF}")), 0xD83D - 0xFFFF);
}

#[test]
fn chars_and_booleans_compare_as_their_classes() {
    assert_eq!(cmp(&Value::Char('a'), &Value::Char('c')), -2);
    assert_eq!(cmp(&Value::Char('z'), &Value::Char('a')), 25);
    assert_eq!(cmp(&Value::Bool(false), &Value::Bool(true)), -1);
    assert_eq!(cmp(&Value::Bool(true), &Value::Bool(true)), 0);
}

#[test]
fn names_compare_namespace_then_name() {
    assert_eq!(cmp(&kw(None, "a"), &kw(None, "c")), -2);
    assert_eq!(cmp(&kw(Some("x"), "a"), &kw(Some("z"), "a")), -2);
    assert_eq!(cmp(&kw(Some("n"), "a"), &kw(None, "a")), 1);
    assert_eq!(cmp(&kw(None, "z"), &kw(Some("n"), "a")), -1);
    let symbol = |name: &str| Value::symbol(Name::simple(name));
    assert_eq!(cmp(&symbol("b"), &symbol("a")), 1);
}

#[test]
fn vectors_compare_length_then_elements() {
    assert_eq!(cmp(&vector(&[1, 2]), &vector(&[1, 3])), -1);
    assert_eq!(cmp(&vector(&[1]), &vector(&[1, 2])), -1);
    assert_eq!(cmp(&vector(&[2]), &vector(&[1, 9])), -1);
    assert_eq!(cmp(&vector(&[4, 5]), &vector(&[4, 5])), 0);
}

#[test]
fn values_of_different_types_are_not_comparable() {
    let error = compare_values(&s("a"), &Value::Int(1)).unwrap_err();
    assert_eq!(error, "compare: não é possível comparar string com integer");
    assert!(compare_values(&Value::Int(1), &s("a")).is_err());
    let list = Value::List(clojure_value::List::empty());
    let other_list = Value::List(clojure_value::List::from_vec(vec![Value::Int(2)]));
    assert!(compare_values(&list, &other_list).is_err());
    assert_eq!(compare_values(&list, &list).unwrap(), 0);
}

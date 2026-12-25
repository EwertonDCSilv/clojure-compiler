//! Unit tests for data values invoked as functions.

use super::*;

fn kw(name: &str) -> Value {
    Value::keyword(clojure_syntax::Name::simple(name))
}

fn call(f: &Value, args: &[Value]) -> Result<Value, String> {
    invoke(f, args).expect("data value")
}

#[test]
fn sets_return_members_and_nil_otherwise() {
    let set = Value::Set(clojure_value::PSet::from(vec![kw("a")]));
    assert_eq!(call(&set, &[kw("a")]), Ok(kw("a")));
    assert_eq!(call(&set, &[kw("b")]), Ok(Value::Nil));
    assert!(call(&set, &[]).unwrap_err().contains("aridade errada"));
    assert!(call(&set, &[kw("a"), kw("b")]).is_err());
}

#[test]
fn maps_look_up_keys_with_an_optional_default() {
    let map = Value::Map(clojure_value::PMap::from_pairs(vec![(
        kw("a"),
        Value::Int(1),
    )]));
    assert_eq!(call(&map, &[kw("a")]), Ok(Value::Int(1)));
    assert_eq!(call(&map, &[kw("b")]), Ok(Value::Nil));
    assert_eq!(call(&map, &[kw("b"), Value::Int(2)]), Ok(Value::Int(2)));
    assert_eq!(call(&map, &[kw("a"), Value::Int(2)]), Ok(Value::Int(1)));
}

#[test]
fn vectors_index_and_reject_bad_indices() {
    let vector = Value::Vector(clojure_value::PVec::from(vec![
        Value::Int(10),
        Value::Int(20),
    ]));
    assert_eq!(call(&vector, &[Value::Int(1)]), Ok(Value::Int(20)));
    assert!(call(&vector, &[Value::Int(2)])
        .unwrap_err()
        .contains("fora dos limites"));
    assert!(call(&vector, &[Value::Int(-1)]).is_err());
    assert!(call(&vector, &[kw("a")])
        .unwrap_err()
        .contains("índice inteiro"));
}

#[test]
fn keywords_and_symbols_look_up_with_an_optional_default() {
    let symbol = Value::symbol(clojure_syntax::Name::simple("s"));
    let map = Value::Map(clojure_value::PMap::from_pairs(vec![
        (kw("a"), Value::Int(1)),
        (symbol.clone(), Value::Int(3)),
    ]));
    assert_eq!(
        call(&kw("a"), std::slice::from_ref(&map)),
        Ok(Value::Int(1))
    );
    assert_eq!(
        call(&kw("b"), &[map.clone(), Value::Int(2)]),
        Ok(Value::Int(2))
    );
    assert_eq!(call(&symbol, std::slice::from_ref(&map)), Ok(Value::Int(3)));
    assert_eq!(
        call(&symbol, &[Value::Nil, Value::Int(4)]),
        Ok(Value::Int(4))
    );
    assert!(call(&kw("a"), &[]).unwrap_err().contains("aridade errada"));
    assert!(call(&symbol, &[map.clone(), map.clone(), map]).is_err());
}

#[test]
fn rejected_counts_follow_the_jvm_arities_of_data() {
    let set = Value::Set(clojure_value::PSet::from(vec![kw("a")]));
    let vector = Value::Vector(clojure_value::PVec::from(vec![Value::Int(1)]));
    assert!(rejects_count(&kw("a"), 0) && rejects_count(&kw("a"), 3));
    assert!(!rejects_count(&kw("a"), 1) && !rejects_count(&kw("a"), 2));
    assert!(rejects_count(&set, 2) && !rejects_count(&set, 1));
    assert!(rejects_count(&vector, 0) && !rejects_count(&vector, 1));
    assert!(!rejects_count(&Value::Int(1), 0));
}

#[test]
fn other_values_are_not_data_functions() {
    assert!(invoke(&Value::Int(1), &[]).is_none());
    assert!(invoke(&Value::Nil, &[Value::Int(1)]).is_none());
}

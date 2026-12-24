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
fn keywords_keep_their_single_argument_lookup() {
    let map = Value::Map(clojure_value::PMap::from_pairs(vec![(
        kw("a"),
        Value::Int(1),
    )]));
    assert_eq!(call(&kw("a"), &[map]), Ok(Value::Int(1)));
    assert!(call(&kw("a"), &[]).unwrap_err().contains("keyword como fn"));
}

#[test]
fn other_values_are_not_data_functions() {
    assert!(invoke(&Value::Int(1), &[]).is_none());
    assert!(invoke(&Value::Nil, &[Value::Int(1)]).is_none());
}

//! Unit tests for reify_identity.rs.

use super::*;
use crate::{hasheq, SymName};

/// A reified map `{:clojure.core/reify sections, :clojure.core/reify-identity identity}`.
fn reified(sections: i64, identity: &Rc<HostObject>) -> Value {
    let key = |name: &str| Value::keyword(SymName::qualified("clojure.core", name));
    let map = PMap::new()
        .assoc(key("reify"), Value::Int(sections))
        .assoc(key(REIFY_IDENTITY_KEY.1), Value::Host(identity.clone()));
    Value::Map(map)
}

fn identity(hash: i64) -> Rc<HostObject> {
    Rc::new(HostObject::new(
        REIFY_IDENTITY_CLASS,
        vec![Value::Int(hash)],
    ))
}

#[test]
fn maps_with_one_identity_are_equal_and_hash_as_the_stored_hash() {
    let shared = identity(33);
    let (a, b) = (reified(1, &shared), reified(2, &shared));
    assert_eq!(a, b);
    assert_eq!(hasheq(&a), 33);
    assert_eq!(hasheq(&b), 33);
}

#[test]
fn maps_with_different_identities_differ_even_with_the_same_hash() {
    let (a, b) = (reified(1, &identity(5)), reified(1, &identity(5)));
    assert_ne!(a, b);
    assert_eq!(hasheq(&a), hasheq(&b));
}

#[test]
fn a_map_without_an_identity_keeps_structural_equality_and_hash() {
    let key = |name: &str| Value::keyword(SymName::qualified("clojure.core", name));
    let plain = Value::Map(
        PMap::new()
            .assoc(key("reify"), Value::Int(1))
            .assoc(key("x"), Value::Int(2)),
    );
    let same = Value::Map(
        PMap::new()
            .assoc(key("x"), Value::Int(2))
            .assoc(key("reify"), Value::Int(1)),
    );
    assert_eq!(plain, same);
    assert_eq!(hasheq(&plain), hasheq(&same));
    assert_ne!(plain, reified(1, &identity(hasheq(&plain).into())));
}

#[test]
fn an_identity_object_of_another_class_is_not_an_identity() {
    let other = Rc::new(HostObject::new("java.lang.Object", vec![Value::Int(7)]));
    let Value::Map(map) = reified(1, &other) else {
        unreachable!()
    };
    assert!(identity_of(&map).is_none());
    assert_eq!(identity_hash(&identity(-1)), -1);
}

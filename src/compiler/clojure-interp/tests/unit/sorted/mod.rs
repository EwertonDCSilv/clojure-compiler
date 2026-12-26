//! Unit tests for sorted.rs.

use super::*;
use clojure_value::pr_str;

fn ints(values: &[i64]) -> Vec<Value> {
    values.iter().map(|&i| Value::Int(i)).collect()
}

#[test]
fn sorted_map_orders_pairs_and_rejects_a_key_without_a_value() {
    let map = sorted_map(&ints(&[3, 30, 1, 10, 3, 31])).expect("a sorted map");
    assert_eq!(pr_str(&map), "{1 10, 3 31}");
    assert_eq!(
        sorted_map(&ints(&[1, 10, 2])).unwrap_err(),
        "No value supplied for key: 2"
    );
}

#[test]
fn natural_order_fails_for_values_compare_cannot_order() {
    let items = [
        Value::Int(1),
        Value::keyword(clojure_syntax::Name::simple("a")),
    ];
    assert!(sorted_map(&[items[0].clone(), Value::Nil, items[1].clone(), Value::Nil]).is_err());
    assert_eq!(natural(&items[0], &items[1]), None);
    assert_eq!(
        natural(&Value::Int(2), &Value::Int(1)),
        Some(Ordering::Greater)
    );
}

#[test]
fn empty_by_builds_by_kind_or_copies_a_collection_order() {
    let comparator = Value::keyword(clojure_syntax::Name::simple("cmp"));
    let map = empty_by(&Value::Int(0), &comparator).expect("a map");
    let set = empty_by(&Value::Int(1), &Value::Nil).expect("a set");
    assert!(matches!(Sorted::of(&map), Some(Sorted::Map(_))));
    assert!(matches!(Sorted::of(&set), Some(Sorted::Set(_))));
    let copy = empty_by(&map, &Value::Nil).expect("a copy");
    let copied = Sorted::of(&copy).expect("sorted");
    assert!(matches!(copied, Sorted::Map(_)));
    assert!(copied.order().comparator == comparator);
    assert!(empty_by(&Value::Int(2), &Value::Nil).is_err());
    assert!(Sorted::of(&Value::Map(PMap::new())).is_none());
}

#[test]
fn set_conj_keeps_an_equal_member() {
    let set = empty_by(&Value::Int(1), &Value::Nil).expect("a set");
    let once = set_conj(&set, &Value::Int(1), compare_naturally).expect("conj");
    let twice = set_conj(&once, &Value::Int(1), compare_naturally).expect("conj");
    assert_eq!(pr_str(&twice), "#{1}");
    let other = Value::Vector(Default::default());
    assert_eq!(
        pr_str(&set_conj(&other, &Value::Int(1), compare_naturally).unwrap()),
        "[]"
    );
}

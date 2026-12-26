//! Unit tests for sorted.rs.

use super::*;

/// The natural order of integers, `None` for any other value.
fn by_int(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
        _ => None,
    }
}

fn natural() -> Order {
    Order {
        comparator: Value::Nil,
        natural: by_int,
    }
}

fn ints(items: &Items<Value>) -> Vec<i64> {
    items
        .items
        .iter()
        .map(|item| match item {
            Value::Int(i) => *i,
            other => panic!("not an integer: {other:?}"),
        })
        .collect()
}

fn set_of(values: &[i64]) -> Items<Value> {
    values.iter().fold(Items::empty(natural()), |items, &i| {
        items.insert(Value::Int(i))
    })
}

#[test]
fn natural_inserts_keep_the_items_ascending_and_unique() {
    assert_eq!(ints(&set_of(&[3, 1, 2, 1])), vec![1, 2, 3]);
    assert_eq!(set_of(&[2, 1]).search(&Value::Int(2)), Ok(1));
    assert_eq!(set_of(&[2, 1]).search(&Value::Int(0)), Err(0));
}

#[test]
fn without_removes_a_present_key_and_ignores_an_absent_one() {
    let items = set_of(&[1, 2, 3]);
    assert_eq!(ints(&items.without(&Value::Int(2))), vec![1, 3]);
    assert_eq!(ints(&items.without(&Value::Int(9))), vec![1, 2, 3]);
    assert_eq!(ints(&items.remove(7)), vec![1, 2, 3]);
}

#[test]
fn search_with_uses_the_given_order_and_reports_its_failure() {
    let descending = set_of(&[1, 2, 3]).items.iter().rev().cloned().collect();
    let items = Items {
        items: Rc::new(descending),
        order: Rc::new(natural()),
    };
    let reverse = |a: &Value, b: &Value| by_int(b, a).ok_or("incomparable");
    assert_eq!(items.search_with(&Value::Int(2), reverse), Ok(Ok(1)));
    assert_eq!(items.search_with(&Value::Int(0), reverse), Ok(Err(3)));
    let failing = |_: &Value, _: &Value| Err::<Ordering, _>("incomparable");
    assert_eq!(
        items.search_with(&Value::Int(2), failing),
        Err("incomparable")
    );
}

#[test]
fn a_map_put_keeps_the_stored_key_and_takes_the_new_value() {
    let pairs = Items::empty(natural()).insert((Value::Int(1), Value::Int(10)));
    let updated = pairs.put(Ok(0), (Value::Int(1), Value::Int(20)));
    assert!(matches!(updated.items[0], (Value::Int(1), Value::Int(20))));
    assert_eq!(pairs.items.len(), 1);
    assert!(matches!(pairs.items[0].1, Value::Int(10)));
}

#[test]
fn a_comparator_collection_falls_back_to_equality_lookups() {
    let order = Order {
        comparator: Value::Bool(true),
        natural: by_int,
    };
    assert!(order.has_comparator());
    let items = Items::empty(order)
        .insert(Value::Int(5))
        .insert(Value::Int(1));
    assert_eq!(ints(&items), vec![5, 1]);
    assert_eq!(items.search(&Value::Int(1)), Ok(1));
    assert!(items.get(&Value::Int(9)).is_none());
    assert_eq!(ints(&items.empty_like()), Vec::<i64>::new());
}

//! Unit tests for queues.rs.

use super::*;

/// The queue of the integers `items`.
fn queue(items: &[i64]) -> Value {
    queue_of(items.iter().map(|&i| Value::Int(i)).collect())
}

#[test]
fn queue_items_reads_a_queue_and_rejects_other_host_objects() {
    let items = queue_items(&queue(&[1, 2])).expect("a queue");
    assert_eq!(items.len(), 2);
    let other = Value::Host(Rc::new(HostObject::new(
        "a.B",
        vec![Value::Vector(PVec::new())],
    )));
    assert!(queue_items(&other).is_none());
    assert!(queue_items(&Value::Vector(PVec::new())).is_none());
}

#[test]
fn pop_drops_the_front_and_keeps_an_empty_queue() {
    let full = queue(&[1, 2, 3]);
    let popped = pop(&full, &queue_items(&full).expect("a queue"));
    let rest = queue_items(&popped).expect("a queue");
    assert!(matches!(rest.first(), Some(Value::Int(2))));
    let empty = queue(&[]);
    let same = pop(&empty, &PVec::new());
    assert!(crate::primitives::identical(&same, &empty));
}

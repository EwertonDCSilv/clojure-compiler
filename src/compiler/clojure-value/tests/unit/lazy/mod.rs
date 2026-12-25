//! Unit tests for lazy.rs: realized items, equality and printing of lazy
//! seqs and cons cells.

use super::*;
use crate::pr_str;
use crate::List;

fn ints(items: &[i64]) -> Value {
    Value::List(List::from_vec(
        items.iter().map(|i| Value::Int(*i)).collect(),
    ))
}

fn realized(seq: Value) -> Value {
    let lazy = LazySeq::new(Value::Nil);
    lazy.set_realized(seq);
    Value::LazySeq(lazy)
}

#[test]
fn a_cons_cell_reads_through_a_realized_lazy_tail() {
    let seq = cons_cell(Value::Int(1), realized(ints(&[2, 3])));
    assert_eq!(
        realized_items(&seq),
        Some(vec![Value::Int(1), Value::Int(2), Value::Int(3)])
    );
    assert_eq!(pr_str(&seq), "(1 2 3)");
    assert_eq!(seq, ints(&[1, 2, 3]));
}

#[test]
fn an_unrealized_lazy_seq_prints_an_ellipsis_and_equals_only_itself() {
    let lazy = Value::LazySeq(LazySeq::new(Value::Nil));
    assert_eq!(realized_items(&lazy), None);
    assert_eq!(pr_str(&cons_cell(Value::Int(1), lazy.clone())), "(...)");
    assert_eq!(lazy, lazy.clone());
    assert_ne!(lazy, Value::LazySeq(LazySeq::new(Value::Nil)));
    assert_ne!(lazy, Value::Nil);
}

#[test]
fn a_thunk_is_taken_once_and_restored_after_a_failure() {
    let lazy = LazySeq::new(Value::Int(7));
    assert_eq!(lazy.take_thunk(), Some(Value::Int(7)));
    assert_eq!(lazy.take_thunk(), None);
    lazy.restore_thunk(Value::Int(8));
    assert_eq!(lazy.take_thunk(), Some(Value::Int(8)));
    assert!(lazy.realized().is_none());
}

#[test]
fn an_empty_realized_lazy_seq_equals_an_empty_list_and_prints_empty() {
    let empty = realized(Value::Nil);
    assert_eq!(empty, Value::List(List::empty()));
    assert_eq!(pr_str(&empty), "()");
    assert_eq!(realized_items(&Value::Int(1)), None);
}

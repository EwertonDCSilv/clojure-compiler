//! Unit tests for primitives/partition.rs.

use super::*;
use clojure_value::pr_str;

fn ints(items: &[i64]) -> Vec<Value> {
    items.iter().map(|n| Value::Int(*n)).collect()
}

fn spec(size: usize, step: usize, pad: Option<&[i64]>, items: &[i64]) -> Spec {
    Spec {
        size,
        step,
        pad: pad.map(ints),
        items: ints(items),
    }
}

fn printed(chunks: Vec<Vec<Value>>) -> String {
    pr_str(&chunks_value(chunks))
}

#[test]
fn full_chunks_drop_the_incomplete_tail() {
    assert_eq!(printed(partition(&spec(2, 2, None, &[1, 2, 3]))), "((1 2))");
    assert_eq!(
        printed(partition(&spec(2, 1, None, &[1, 2, 3]))),
        "((1 2) (2 3))"
    );
    assert_eq!(
        printed(partition(&spec(1, 3, None, &[1, 2, 3, 4]))),
        "((1) (4))"
    );
    assert_eq!(printed(partition(&spec(2, 2, None, &[]))), "()");
}

#[test]
fn a_pad_completes_only_the_last_chunk() {
    assert_eq!(
        printed(partition(&spec(3, 3, Some(&[9]), &[1, 2, 3, 4]))),
        "((1 2 3) (4 9))"
    );
    assert_eq!(
        printed(partition(&spec(3, 3, Some(&[8, 9, 7]), &[1, 2, 3, 4]))),
        "((1 2 3) (4 8 9))"
    );
    assert_eq!(
        printed(partition(&spec(2, 2, Some(&[9]), &[1, 2]))),
        "((1 2))"
    );
}

#[test]
fn arguments_are_validated() {
    let err = |a: &[Value]| Spec::of(a).unwrap_err();
    assert!(err(&[Value::Int(0), Value::Nil]).contains("positivos, recebeu 0"));
    assert!(err(&[Value::Int(2), Value::Int(-1), Value::Nil]).contains("recebeu -1"));
    assert!(err(&[Value::Float(1.0), Value::Nil]).contains("esperava inteiro"));
    assert!(err(&[Value::Int(1)]).contains("2 a 4 argumentos"));
    assert!(err(&[Value::Int(1), Value::Int(1)]).contains("não é sequenciável"));
    assert!(
        Spec::of(&[Value::Int(2), Value::Int(1), Value::Nil, Value::Nil])
            .unwrap()
            .pad
            .unwrap()
            .is_empty()
    );
}

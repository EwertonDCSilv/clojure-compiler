//! Unit tests for generated-name numbering.

use super::*;
use clojure_value::pr_str;

#[test]
fn clones_share_one_increasing_sequence() {
    let counter = GensymCounter::default();
    let clone = counter.clone();
    assert_eq!(counter.next(), 1);
    assert_eq!(clone.next(), 2);
    assert_eq!(GensymCounter::default().next(), 1);
}

#[test]
fn gensym_names_follow_the_jvm_shapes() {
    let counter = GensymCounter::default();
    assert_eq!(pr_str(&gensym(&counter, &[]).unwrap()), "G__1");
    let prefix = Value::str("logger-");
    assert_eq!(pr_str(&gensym(&counter, &[prefix]).unwrap()), "logger-2");
    let error = gensym(&counter, &[Value::Nil, Value::Nil]).unwrap_err();
    assert!(error.contains("gensym"), "{error}");
}

#[test]
fn gensym_next_draws_from_the_gensym_sequence() {
    let counter = GensymCounter::default();
    assert_eq!(pr_str(&gensym_next(&counter, &[]).unwrap()), "1");
    assert_eq!(pr_str(&gensym(&counter, &[]).unwrap()), "G__2");
    assert!(gensym_next(&counter, &[Value::Nil]).is_err());
}

//! Unit tests for primitives/collections.rs.

use super::*;
use clojure_value::pr_str;

fn printed(src: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    pr_str(&it.eval_source("test", src).expect("deve avaliar"))
}

fn ints(items: &[i64]) -> Value {
    Value::Set(
        items
            .iter()
            .map(|n| Value::Int(*n))
            .collect::<clojure_value::PSet>(),
    )
}

#[test]
fn empty_keeps_the_collection_kind_and_gives_nil_otherwise() {
    assert_eq!(pr_str(&empty(&ints(&[1]))), "#{}");
    assert_eq!(
        printed("[(empty [1]) (empty '(1)) (empty {:a 1}) (empty \"s\") (empty 3)]"),
        "[[] () {} nil nil]"
    );
}

#[test]
fn identical_follows_jvm_object_identity() {
    let shared = ints(&[1]);
    assert!(identical(&shared, &shared.clone()));
    assert!(!identical(&ints(&[1]), &ints(&[1])));
    assert!(identical(&Value::Int(127), &Value::Int(127)));
    assert!(!identical(&Value::Int(128), &Value::Int(128)));
    assert!(identical(&Value::Char('a'), &Value::Char('a')));
    assert!(!identical(&Value::Char('é'), &Value::Char('é')));
    assert!(!identical(&Value::Float(1.0), &Value::Float(1.0)));
    assert_eq!(
        printed("[(identical? :a :a) (identical? nil false)]"),
        "[true false]"
    );
}

#[test]
fn namespace_and_sequential_inspect_names_and_collections() {
    assert_eq!(
        printed("[(namespace :a/b) (namespace 'c) (sequential? '(1)) (sequential? #{})]"),
        "[\"a\" nil true false]"
    );
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    assert!(it.eval_source("test", "(namespace 1)").is_err());
}

#[test]
fn maps_are_seqs_of_entry_vectors() {
    assert_eq!(
        printed("[(first {:a 1}) (rest {:a 1 :b 2}) (seq {:a 1})]"),
        "[[:a 1] ([:b 2]) ([:a 1])]"
    );
    assert_eq!(
        printed("[(key (first {:k :v})) (val (first {:k :v})) (into [] {:a 1})]"),
        "[:k :v [[:a 1]]]"
    );
}

#[test]
fn disj_removes_keys_and_keeps_nil() {
    assert_eq!(printed("(disj #{1 2 3} 2)"), "#{1 3}");
    assert_eq!(printed("(disj #{1 2} 3)"), "#{1 2}");
    assert_eq!(printed("(disj #{:a :b :c} :a :c)"), "#{:b}");
    assert_eq!(printed("(disj #{1})"), "#{1}");
    assert_eq!(printed("(disj nil 1)"), "nil");
}

#[test]
fn partition_by_splits_runs_of_equal_keys() {
    assert_eq!(
        printed("(partition-by odd? [1 1 2 4 3])"),
        "((1 1) (2 4) (3))"
    );
    assert_eq!(
        printed("(partition-by identity [nil nil 1])"),
        "((nil nil) (1))"
    );
    assert_eq!(printed("(partition-by odd? [])"), "()");
}

#[test]
fn tree_seq_walks_depth_first_in_pre_order() {
    assert_eq!(
        printed("(tree-seq vector? seq [1 [2 [3]] 4])"),
        "([1 [2 [3]] 4] 1 [2 [3]] 2 [3] 3 4)"
    );
    assert_eq!(printed("(tree-seq vector? seq 7)"), "(7)");
}

#[test]
fn get_returns_the_default_only_for_an_absent_key() {
    assert_eq!(printed("(get {:a nil} :a 9)"), "nil");
    assert_eq!(printed("(get {:a 1} :b 9)"), "9");
    assert_eq!(printed("(get nil :a 9)"), "9");
    assert_eq!(printed("(get [1 2] 5 :none)"), ":none");
}

#[test]
fn conj_without_arguments_is_an_empty_vector_for_transducing_contexts() {
    assert_eq!(
        printed("[(conj) (conj [1]) (transduce (interpose :s) conj [1 2])]"),
        "[[] [1] [1 :s 2]]"
    );
}

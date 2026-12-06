//! Unit tests for fn_conditions.rs.

use super::*;

fn expanded(source: &str) -> Option<String> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    let Form::Symbol(head) = &items[0].node else {
        panic!("head")
    };
    expand(&head.name, &items[1..], form.span).map(|f| f.node.to_string())
}

#[test]
fn pre_conditions_become_assertions_before_the_body() {
    assert_eq!(
        expanded("(fn [n] {:pre [(pos? n) (even? n)]} (inc n) n)").unwrap(),
        "(fn [n] (clojure.core/assert (pos? n)) (clojure.core/assert (even? n)) (inc n) n)"
    );
}

#[test]
fn post_conditions_check_the_result_bound_to_percent() {
    assert_eq!(
        expanded("(defn f \"doc\" [n] {:pre [(pos? n)] :post [(odd? %)]} (inc n))").unwrap(),
        "(defn f \"doc\" [n] (clojure.core/assert (pos? n)) (let* [% (do (inc n))] (clojure.core/assert (odd? %)) %))"
    );
}

#[test]
fn every_arity_and_a_named_fn_are_rewritten() {
    assert_eq!(
        expanded("(fn g ([x] {:post [%]} x) ([x y] [x y]))").unwrap(),
        "(fn g ([x] (let* [% (do x)] (clojure.core/assert %) %)) ([x y] [x y]))"
    );
    assert_eq!(
        expanded("(defn- h ([x] {:pre [x]} x) {:added \"1\"})").unwrap(),
        "(defn- h ([x] (clojure.core/assert x) x) {:added \"1\"})"
    );
}

#[test]
fn a_map_without_conditions_is_dropped_but_the_rest_stays_in_a_do() {
    assert_eq!(
        expanded("(fn [] {:doc 1} {:a 2} 3)").unwrap(),
        "(fn [] (do {:a 2} 3))"
    );
}

#[test]
fn a_lone_map_malformed_conditions_and_other_heads_are_left_alone() {
    assert_eq!(expanded("(fn [n] {:pre [(pos? n)]})"), None);
    assert_eq!(expanded("(fn [n] n)"), None);
    assert_eq!(expanded("(fn [n] {:pre (pos? n)} n)"), None);
    assert_eq!(expanded("(fn* [n] {:pre [n]} n)"), None);
    assert_eq!(expanded("(fn ([n] n) ([a b] a))"), None);
}

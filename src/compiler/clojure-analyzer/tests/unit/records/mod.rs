//! Unit tests for records.rs.

use super::*;

fn split_source(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    split_inline_impls(&forms)
        .iter()
        .map(|f| f.node.to_string())
        .collect()
}

#[test]
fn inline_methods_become_an_extend_type_with_fields_bound() {
    assert_eq!(
        split_source("(defrecord P [a b] Proto (m [this x] (+ a x)))"),
        vec![
            "(defrecord P [a b])".to_string(),
            "(extend-type P Proto (m [__cljn_rec_p0 __cljn_rec_p1] (clojure.core/let [a (clojure.core/get __cljn_rec_p0 :a) b (clojure.core/get __cljn_rec_p0 :b) this __cljn_rec_p0 x __cljn_rec_p1] (+ a x))))".to_string(),
        ]
    );
}

#[test]
fn plain_records_and_other_forms_are_unchanged() {
    assert_eq!(
        split_source("(defrecord P [a]) (f 1)"),
        vec!["(defrecord P [a])", "(f 1)"]
    );
}

fn factories(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    with_map_factories(split_inline_impls(&forms))
        .iter()
        .map(|f| f.node.to_string())
        .collect()
}

#[test]
fn every_record_gets_a_map_factory_right_after_it() {
    assert_eq!(
        factories("(defrecord P [a b]) (f (map->P {}))"),
        vec![
            "(defrecord P [a b])",
            "(defn map->P [m] (clojure.core/reduce-kv (clojure.core/fn [r k v] (clojure.core/assoc r k v)) (->P (clojure.core/get m :a) (clojure.core/get m :b)) m))",
            "(f (map->P {}))",
        ]
    );
}

#[test]
fn a_record_without_fields_gets_a_factory_through_a_qualified_mention() {
    assert_eq!(
        factories("(defrecord E []) (def x [r/map->E])"),
        vec![
            "(defrecord E [])",
            "(defn map->E [m] (clojure.core/reduce-kv (clojure.core/fn [r k v] (clojure.core/assoc r k v)) (->E) m))",
            "(def x [r/map->E])",
        ]
    );
}

#[test]
fn unmentioned_factories_are_not_generated() {
    assert_eq!(
        factories("(defrecord P [a]) (defrecord Q [b]) {:f map->Q}"),
        vec!["(defrecord P [a])", "(defrecord Q [b])", "(defn map->Q [m] (clojure.core/reduce-kv (clojure.core/fn [r k v] (clojure.core/assoc r k v)) (->Q (clojure.core/get m :b)) m))", "{:f map->Q}"]
    );
}

#[test]
fn records_with_inline_methods_get_their_factory_after_the_plain_record() {
    let forms = factories("(defrecord P [a] Proto (m [this] (map->P {})))");
    assert_eq!(forms.len(), 3);
    assert_eq!(forms[0], "(defrecord P [a])");
    assert!(forms[1].starts_with("(defn map->P [m]"));
    assert!(forms[2].starts_with("(extend-type P Proto"));
}

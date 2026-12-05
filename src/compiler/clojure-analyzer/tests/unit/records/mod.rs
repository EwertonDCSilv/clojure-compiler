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
            "(extend-type P Proto (m [__cljn_rec_p0 __cljn_rec_p1] (let [a (clojure.core/get __cljn_rec_p0 :a) b (clojure.core/get __cljn_rec_p0 :b) this __cljn_rec_p0 x __cljn_rec_p1] (+ a x))))".to_string(),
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

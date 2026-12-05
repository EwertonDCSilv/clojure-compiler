//! Unit tests for top_level.rs.

use super::*;

fn params(source: &str) -> Option<(Vec<String>, Option<String>)> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    parse_params(&form)
}

#[test]
fn parse_params_splits_fixed_and_rest_names() {
    assert_eq!(params("[]"), Some((vec![], None)));
    assert_eq!(params("[a b]"), Some((vec!["a".into(), "b".into()], None)));
    assert_eq!(
        params("[a & more]"),
        Some((vec!["a".into()], Some("more".into())))
    );
    assert_eq!(
        params("[^long a & ^:m xs]"),
        Some((vec!["a".into()], Some("xs".into())))
    );
}

#[test]
fn parse_params_rejects_anything_but_one_name_after_the_rest_marker() {
    for source in [
        "[a &]",
        "[a & b c]",
        "[a & b & c]",
        "[a & &]",
        "[a & [b]]",
        "[[a] b]",
        "[a/b]",
        "(a b)",
    ] {
        assert_eq!(params(source), None, "source: {source}");
    }
}

fn defn_arities(source: &str) -> Option<Vec<usize>> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    match_defn(&form).map(|(_, methods)| methods.iter().map(|m| m.0.len()).collect())
}

#[test]
fn match_defn_skips_docstring_and_attribute_maps() {
    assert_eq!(
        defn_arities("(defn f \"doc\" {:added \"1\"} [x] x)"),
        Some(vec![1])
    );
    assert_eq!(
        defn_arities("(defn f {:added \"1\"} [x y] x)"),
        Some(vec![2])
    );
    assert_eq!(
        defn_arities("(defn f \"doc\" ([x] x) ([x y] y) {:added \"2\"})"),
        Some(vec![1, 2])
    );
    // A single-arity body ending in a map literal keeps its body.
    assert_eq!(defn_arities("(defn f [x] {:a x})"), Some(vec![1]));
}

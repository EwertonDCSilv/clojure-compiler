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

//! Unit tests for metadata.rs.

use super::*;
use crate::read_all;

/// Reads one form from `source` and prints it as `clojure-native read` does.
fn printed(source: &str) -> String {
    read_all(0, source).unwrap().remove(0).node.to_string()
}

/// Reads `source` and returns the first diagnostic's code and byte range.
fn first_error(source: &str) -> (&'static str, u32, u32) {
    let error = read_all(0, source).unwrap_err().items.remove(0);
    let span = error.span.expect("reader diagnostics carry a span");
    (error.code, span.start, span.end)
}

#[test]
fn shorthand_descriptors_normalize_to_maps() {
    let cases = [
        ("^:private x", "^{:private true} x"),
        ("^String x", "^String x"),
        ("^{:tag String} x", "^String x"),
        ("^\"[J\" x", "^\"[J\" x"),
        ("^[long String] x", "^{:param-tags [long String]} x"),
        ("^{:doc \"d\"} x", "^{:doc \"d\"} x"),
        ("^:tag x", "^true x"),
        ("^{} x", "x"),
        ("^^:z {:b 1} x", "^{:b 1} x"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
}

#[test]
fn chained_metadata_merges_outer_over_inner() {
    let cases = [
        ("^:a ^:b x", "^{:b true, :a true} x"),
        ("^{:a 1} ^{:a 2 :b 3} x", "^{:a 1, :b 3} x"),
        (
            "^:a ^String ^[A] x",
            "^{:param-tags [A], :tag String, :a true} x",
        ),
        ("^:a ^:a x", "^{:a true} x"),
        ("#^:a ^:b x", "^{:b true, :a true} x"),
    ];
    for (source, expected) in cases {
        assert_eq!(printed(source), expected, "{source:?}");
    }
    // The merge produces one wrapper around the unannotated target.
    let form = read_all(0, "^:a ^:b x").unwrap().remove(0);
    let Form::Meta { form: target, .. } = form.node else {
        panic!("expected metadata");
    };
    assert_eq!(target.node, Form::sym("x"));
}

#[test]
fn metadata_applies_to_symbols_and_collections() {
    for source in [
        "^:m (a)",
        "^:m [1]",
        "^:m {:a 1}",
        "^:m #{1}",
        "^:m 'x",
        "^:m #(f %)",
        "^:m @a",
    ] {
        assert!(read_all(0, source).is_ok(), "{source:?}");
    }
}

#[test]
fn invalid_descriptor_is_rejected_before_the_target() {
    for (source, start, end) in [
        ("^1 x", 1, 2),
        ("^1", 1, 2),
        ("^#{1} x", 1, 5),
        ("^(f) x", 1, 4),
        ("^:a ^1 x", 5, 6),
    ] {
        assert_eq!(first_error(source), ("E0027", start, end), "{source:?}");
    }
    let error = read_all(0, "^1 x").unwrap_err().items.remove(0);
    assert!(
        error
            .message
            .contains("símbolo, keyword, string, map ou vetor"),
        "{}",
        error.message
    );
}

#[test]
fn metadata_on_a_value_without_metadata_is_rejected() {
    let cases = [
        ("^:m 1", 0, 5),
        ("^:m \"s\"", 0, 7),
        ("^:m :k", 0, 6),
        ("^:m nil", 0, 7),
        ("^:m #\"r\"", 0, 8),
        ("^:m \\a", 0, 6),
        ("^:m ##Inf", 0, 9),
        ("^:m ^:n 1", 4, 9),
        ("[^:m 1]", 1, 6),
    ];
    for (source, start, end) in cases {
        assert_eq!(first_error(source), ("E0027", start, end), "{source:?}");
    }
    let error = read_all(0, "^:m 1").unwrap_err().items.remove(0);
    assert!(
        error.message.contains("símbolos e coleções"),
        "{}",
        error.message
    );
}

#[test]
fn missing_forms_keep_the_prefix_diagnostic() {
    assert_eq!(first_error("^:a").0, "E0033");
    assert_eq!(first_error("^").0, "E0033");
}

#[test]
fn entries_of_each_descriptor_kind() {
    let span = clojure_span::Span::point(0, 0);
    let sf = |node| Spanned::new(node, span);
    let keys = |meta: Form| -> Option<Vec<String>> {
        metadata_entries(&sf(meta)).map(|pairs| {
            pairs
                .iter()
                .map(|(k, v)| format!("{} {}", k.node, v.node))
                .collect()
        })
    };
    assert_eq!(keys(Form::kw("a")), Some(vec![":a true".into()]));
    assert_eq!(keys(Form::sym("T")), Some(vec![":tag T".into()]));
    assert_eq!(keys(Form::Str("T".into())), Some(vec![":tag \"T\"".into()]));
    assert_eq!(
        keys(Form::Vector(vec![])),
        Some(vec![":param-tags []".into()])
    );
    assert_eq!(keys(Form::Int(1)), None);
    assert_eq!(keys(Form::Nil), None);
}

//! Unit tests for parsing `try` forms.

use super::try_parts;
use clojure_span::Span;

fn parts_of(source: &str) -> Result<(usize, Vec<&'static str>, bool), String> {
    let forms = clojure_reader::read_all(0, source).expect("read");
    let clojure_syntax::Form::List(items) = &forms[0].node else {
        panic!("list")
    };
    try_parts(&items[1..], Span::new(0, 0, 0))
        .map(|parts| {
            let classes = parts.catches.iter().map(|c| c.class).collect();
            (parts.body.len(), classes, parts.finally.is_some())
        })
        .map_err(|error| error.msg)
}

#[test]
fn a_try_splits_into_body_catches_and_finally() {
    let parts = parts_of(
        "(try a b (catch Exception e c) (catch clojure.lang.ExceptionInfo e d) (finally f))",
    );
    assert_eq!(
        parts,
        Ok((
            2,
            vec!["java.lang.Exception", "clojure.lang.ExceptionInfo"],
            true
        ))
    );
    assert_eq!(parts_of("(try)"), Ok((0, vec![], false)));
}

#[test]
fn malformed_clauses_are_rejected() {
    for (source, fragment) in [
        ("(try (catch Exception e 1) 2)", "forma após catch"),
        (
            "(try (finally 1) (catch Exception e 2))",
            "cláusula após finally",
        ),
        ("(try (catch Exception))", "catch requer classe e local"),
        ("(try (catch Nope e 1))", "Nope"),
    ] {
        let error = parts_of(source).unwrap_err();
        assert!(error.contains(fragment), "{source}: {error}");
    }
}

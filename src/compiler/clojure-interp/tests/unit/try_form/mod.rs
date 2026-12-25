//! Unit tests for parsing `try` forms.

use super::try_parts;
use clojure_span::Span;

fn parts_of(source: &str) -> Result<(usize, Vec<&'static str>, bool), String> {
    let forms = clojure_reader::read_all(0, source).expect("read");
    let clojure_syntax::Form::List(items) = &forms[0].node else {
        panic!("list")
    };
    let imported =
        |short: &str| (short == "ExceptionInfo").then(|| "clojure.lang.ExceptionInfo".to_string());
    try_parts(&items[1..], Span::new(0, 0, 0), &imported)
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

/// The printed value of `source`, or the interpreter's error message.
fn printed(source: &str) -> Result<String, String> {
    let mut interp = crate::test_support::with_core().expect("core");
    interp
        .eval_source("t.clj", source)
        .map(|value| clojure_value::pr_str(&value))
        .map_err(|error| error.msg)
}

#[test]
fn a_throwable_host_object_is_thrown_as_its_exception() {
    let source =
        "(try (throw (__cljn-host-object 'java.lang.IllegalStateException [\"m\" nil nil])) \
                  (catch IllegalStateException e [(ex-message e) (instance? RuntimeException e)]))";
    assert_eq!(printed(source).unwrap(), "[\"m\" true]");
    let error = printed("(throw (__cljn-host-object 'a.B [\"m\" nil nil]))").unwrap_err();
    assert!(error.contains("throw requer uma exceção"), "{error}");
}

#[test]
fn ex_info_keeps_the_metadata_and_record_type_of_its_data() {
    let meta = "(meta (ex-data (ex-info \"m\" ^:w {:a 1})))";
    assert_eq!(printed(meta).unwrap(), "{:w true}");
    let record =
        "(defrecord R [a]) (let [d (ex-data (ex-info \"m\" (->R 1)))] [(instance? R d) (:a d)])";
    assert_eq!(printed(record).unwrap(), "[true 1]");
}

#[test]
fn a_catch_class_may_be_the_short_name_of_an_import() {
    assert_eq!(
        parts_of("(try 1 (catch ExceptionInfo e 2))"),
        Ok((1, vec!["clojure.lang.ExceptionInfo"], false))
    );
    assert!(parts_of("(try 1 (catch NoSuchImport e 2))")
        .unwrap_err()
        .contains("classe desconhecida em catch: NoSuchImport"));
}

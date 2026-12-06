//! Unit tests for loops.rs.

use super::*;

/// The expansion of macro call `source` as text, or `None` when unexpanded.
fn expanded(source: &str) -> Option<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let Form::List(items) = forms[0].node.strip_meta() else {
        panic!("not a call");
    };
    let Form::Symbol(op) = items[0].node.strip_meta() else {
        panic!("no operator");
    };
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}__{counter}")
    };
    expand(&op.name, &items[1..], forms[0].span, &mut gensym).map(|f| f.node.to_string())
}

#[test]
fn dotimes_counts_from_zero_below_a_long_limit() {
    assert_eq!(
        expanded("(dotimes [i (f)] (a i) (b))").as_deref(),
        Some(
            "(let* [dotimes__1 (clojure.core/long (f))] (loop* [i 0] \
             (if (clojure.core/< i dotimes__1) (do (a i) (b) (recur (clojure.core/inc i))))))"
        )
    );
}

#[test]
fn while_repeats_its_body_while_the_test_holds() {
    assert_eq!(
        expanded("(while (p) (a))").as_deref(),
        Some("(loop* [] (if (p) (do (a) (recur))))")
    );
    assert_eq!(
        expanded("(while (p))").as_deref(),
        Some("(loop* [] (if (p) (do (recur))))")
    );
}

#[test]
fn malformed_calls_and_other_names_stay_unexpanded() {
    for source in [
        "(dotimes)",
        "(dotimes i 3)",
        "(dotimes [i] 1)",
        "(dotimes [[a b] 3] 1)",
        "(dotimes [ns/i 3] 1)",
        "(while)",
        "(when x 1)",
    ] {
        assert_eq!(expanded(source), None, "{source}");
    }
}

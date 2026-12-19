//! Unit tests for the `proxy [ThreadLocal]` expansion (#899).

use super::*;

/// Expands the first form of `source` as a `proxy` call.
fn expanded(source: &str) -> Option<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let Form::List(items) = &forms[0].node else {
        panic!("not a list");
    };
    expand("proxy", &items[1..], forms[0].span).map(|form| form.node.to_string())
}

#[test]
fn thread_local_proxy_becomes_with_initial() {
    assert_eq!(
        expanded("(proxy [ThreadLocal] [] (initialValue [] (prn 1) 2))").as_deref(),
        Some("(java.lang.ThreadLocal/withInitial (fn* [] (prn 1) 2))")
    );
    assert_eq!(
        expanded("(proxy [java.lang.ThreadLocal] [] (initialValue []))").as_deref(),
        Some("(java.lang.ThreadLocal/withInitial (fn* []))")
    );
}

#[test]
fn other_proxy_forms_stay_unexpanded() {
    for source in [
        "(proxy [Object] [] (toString [] \"x\"))",
        "(proxy [ThreadLocal Runnable] [] (initialValue [] 1))",
        "(proxy [ThreadLocal] [1] (initialValue [] 1))",
        "(proxy [ThreadLocal] [] (get [] 1))",
        "(proxy [ThreadLocal] [] (initialValue [x] x))",
        "(proxy [ThreadLocal] [] (initialValue [] 1) (remove [] nil))",
        "(proxy [ThreadLocal] [])",
    ] {
        assert_eq!(expanded(source), None, "{source}");
    }
}

#[test]
fn other_names_are_not_proxy() {
    let forms = clojure_reader::read_all(0, "(reify [ThreadLocal] [] (initialValue [] 1))")
        .expect("reader");
    let Form::List(items) = &forms[0].node else {
        panic!("not a list");
    };
    assert!(expand("reify", &items[1..], forms[0].span).is_none());
}

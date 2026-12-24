//! Unit tests for host_macros.rs.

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
        format!("{prefix}{counter}")
    };
    expand(&op.name, &items[1..], forms[0].span, &mut gensym).map(|f| f.node.to_string())
}

#[test]
fn time_prints_the_elapsed_milliseconds_and_returns_the_value() {
    assert_eq!(
        expanded("(time (f))").as_deref(),
        Some(
            "(clojure.core/let [start__1__auto__ (java.lang.System/nanoTime) value__2__auto__ (f)] \
             (clojure.core/prn (clojure.core/str \"Elapsed time: \" (clojure.core// \
             (clojure.core/double (clojure.core/- (java.lang.System/nanoTime) start__1__auto__)) \
             1000000.0) \" msecs\")) value__2__auto__)"
        )
    );
    assert_eq!(expanded("(time)"), None);
    assert_eq!(expanded("(time a b)"), None);
}

#[test]
fn memfn_calls_the_method_on_its_first_argument() {
    assert_eq!(
        expanded("(memfn substring start end)").as_deref(),
        Some("(clojure.core/fn [target__1__auto__ start end] (. target__1__auto__ (substring start end)))")
    );
    assert_eq!(
        expanded("(memfn ^String toUpperCase)").as_deref(),
        Some("(clojure.core/fn [^String target__1__auto__] (. target__1__auto__ (toUpperCase)))")
    );
    assert_eq!(expanded("(memfn)"), None);
    assert_eq!(expanded("(memfn \"m\")"), None);
}

#[test]
fn locking_evaluates_the_lock_once_before_the_body() {
    assert_eq!(
        expanded("(locking l (a) (b))").as_deref(),
        Some("(do l (a) (b))")
    );
    assert_eq!(expanded("(locking l)").as_deref(), Some("(do l nil)"));
    assert_eq!(expanded("(locking)"), None);
}

#[test]
fn with_redefs_maps_each_var_to_its_value_around_a_thunk() {
    assert_eq!(
        expanded("(with-redefs [a 1 b (f)] (g) (h))").as_deref(),
        Some(
            "(clojure.core/with-redefs-fn (clojure.core/hash-map (var a) 1 (var b) (f)) \
             (clojure.core/fn [] (g) (h)))"
        )
    );
    assert_eq!(expanded("(with-redefs [a] x)"), None);
    assert_eq!(expanded("(with-redefs (a 1) x)"), None);
    assert_eq!(expanded("(with-redefs)"), None);
}

#[test]
fn other_names_stay_unexpanded() {
    assert_eq!(expanded("(dotimes [i 3] i)"), None);
}

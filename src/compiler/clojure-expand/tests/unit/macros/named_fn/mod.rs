//! Unit tests for named_fn.rs.

use super::*;

fn expanded(source: &str) -> Option<String> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    expand("fn", &items[1..], form.span, &mut gensym).map(|f| f.node.to_string())
}

#[test]
fn a_self_referring_named_fn_goes_through_a_cell() {
    assert_eq!(
        expanded("(fn f [n] (f n))").unwrap(),
        "(let* [cell__1__auto__ (clojure.core/atom nil) self__2__auto__ (clojure.core/fn [n] (let* [f (clojure.core/deref cell__1__auto__)] (f n)))] (clojure.core/reset! cell__1__auto__ self__2__auto__))"
    );
    assert_eq!(
        expanded("(fn f ([] (f 1)) ([n] n))").unwrap(),
        "(let* [cell__1__auto__ (clojure.core/atom nil) self__2__auto__ (clojure.core/fn ([] (let* [f (clojure.core/deref cell__1__auto__)] (f 1))) ([n] (let* [f (clojure.core/deref cell__1__auto__)] n)))] (clojure.core/reset! cell__1__auto__ self__2__auto__))"
    );
}

#[test]
fn unused_names_and_unnamed_fns_are_left_alone() {
    assert_eq!(expanded("(fn f [n] n)"), None);
    assert_eq!(expanded("(fn [n] n)"), None);
    assert_eq!(expanded("(fn a/f [n] (a/f n))"), None);
}

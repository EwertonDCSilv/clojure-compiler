//! Unit tests for letfn.rs.

use super::*;
use clojure_syntax::Form;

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
    expand("letfn", &items[1..], form.span, &mut gensym).map(|f| f.node.to_string())
}

#[test]
fn functions_that_call_each_other_go_through_cells() {
    assert_eq!(
        expanded("(letfn [(f [n] (g n)) (g [n] (f n))] (f 1))").unwrap(),
        "(let* [cell1 (clojure.core/atom nil) cell2 (clojure.core/atom nil) \
         f (fn [n] (let* [g (clojure.core/deref cell2)] (g n))) \
         g (fn [n] (let* [f (clojure.core/deref cell1)] (f n)))] \
         (clojure.core/reset! cell1 f) (clojure.core/reset! cell2 g) (f 1))"
    );
}

#[test]
fn each_arity_binds_only_the_names_it_mentions() {
    assert_eq!(
        expanded("(letfn [(f ([] (f 1)) ([n] n))] (f))").unwrap(),
        "(let* [cell1 (clojure.core/atom nil) \
         f (fn ([] (let* [f (clojure.core/deref cell1)] (f 1))) ([n] n))] \
         (clojure.core/reset! cell1 f) (f))"
    );
}

#[test]
fn non_recursive_functions_are_plain_locals() {
    assert_eq!(
        expanded("(letfn [(f [n] n) (g [n] (inc n))] (g (f 1)) 2)").unwrap(),
        "(let* [f (fn [n] n) g (fn [n] (inc n))] (g (f 1)) 2)"
    );
    assert_eq!(expanded("(letfn [] 1)").unwrap(), "(let* [] 1)");
}

#[test]
fn malformed_letfn_and_other_heads_are_left_alone() {
    assert_eq!(expanded("(letfn (f [n] n) 1)"), None);
    assert_eq!(expanded("(letfn [f] 1)"), None);
    assert_eq!(expanded("(letfn [(a/f [n] n)] 1)"), None);
    assert_eq!(expanded("(letfn [(f)] 1)"), None);
    assert_eq!(expanded("(letfn)"), None);
}

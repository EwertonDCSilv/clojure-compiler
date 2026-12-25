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
    let Form::Symbol(head) = &items[0].node else {
        panic!("symbol head")
    };
    let once = expand(&head.name, &items[1..], form.span, &mut gensym)?;
    let Form::List(star) = &once.node else {
        return Some(once.node.to_string());
    };
    if head.name != "letfn" {
        return Some(once.node.to_string());
    }
    expand("letfn*", &star[1..], once.span, &mut gensym).map(|f| f.node.to_string())
}

#[test]
fn letfn_takes_one_step_to_the_jvm_letfn_star() {
    let form = clojure_reader::read_all(0, "(letfn [(f [x] (g x)) (g ([y] y) ([y z] z))] (f 1))")
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    let mut gensym = |prefix: &str| prefix.to_owned();
    assert_eq!(
        expand("letfn", &items[1..], form.span, &mut gensym).map(|f| f.node.to_string()),
        Some(
            "(letfn* [f (clojure.core/fn f [x] (g x)) g (clojure.core/fn g ([y] y) ([y z] z))] (f 1))"
                .into()
        )
    );
}

#[test]
fn functions_that_call_each_other_go_through_cells() {
    assert_eq!(
        expanded("(letfn [(f [n] (g n)) (g [n] (f n))] (f 1))").unwrap(),
        "(let* [cell__1__auto__ (clojure.core/atom nil) cell__2__auto__ (clojure.core/atom nil) \
         f (clojure.core/fn [n] (let* [g (clojure.core/deref cell__2__auto__)] (g n))) \
         g (clojure.core/fn [n] (let* [f (clojure.core/deref cell__1__auto__)] (f n)))] \
         (clojure.core/reset! cell__1__auto__ f) (clojure.core/reset! cell__2__auto__ g) (f 1))"
    );
}

#[test]
fn each_arity_binds_only_the_names_it_mentions() {
    assert_eq!(
        expanded("(letfn [(f ([] (f 1)) ([n] n))] (f))").unwrap(),
        "(let* [cell__1__auto__ (clojure.core/atom nil) \
         f (clojure.core/fn ([] (let* [f (clojure.core/deref cell__1__auto__)] (f 1))) ([n] n))] \
         (clojure.core/reset! cell__1__auto__ f) (f))"
    );
}

#[test]
fn non_recursive_functions_are_plain_locals() {
    assert_eq!(
        expanded("(letfn [(f [n] n) (g [n] (inc n))] (g (f 1)) 2)").unwrap(),
        "(let* [f (clojure.core/fn [n] n) g (clojure.core/fn [n] (inc n))] (g (f 1)) 2)"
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

#[test]
fn letfn_star_pairs_share_the_letfn_lowering() {
    assert_eq!(
        expanded("(letfn* [f (fn f [n] (g n)) g (fn g [n] (f n))] (f 1))"),
        expanded("(letfn [(f [n] (g n)) (g [n] (f n))] (f 1))")
    );
    assert_eq!(
        expanded("(letfn* [f (fn* ([] (f 1)) ([n] n))] (f))"),
        expanded("(letfn [(f ([] (f 1)) ([n] n))] (f))")
    );
    assert_eq!(
        expanded("(letfn* [f (clojure.core/fn [x] x)] (f 2))").unwrap(),
        "(let* [f (clojure.core/fn [x] x)] (f 2))"
    );
    assert_eq!(expanded("(letfn* [] 1)").unwrap(), "(let* [] 1)");
}

#[test]
fn letfn_star_keeps_a_function_name_that_differs_from_its_binding() {
    assert_eq!(
        expanded("(letfn* [f (fn g [n] (g n))] (f 1))").unwrap(),
        "(let* [f (clojure.core/fn g [n] (g n))] (f 1))"
    );
}

#[test]
fn malformed_letfn_star_is_left_alone() {
    for source in [
        "(letfn* (f (fn [] 1)) 1)",
        "(letfn* [f] 1)",
        "(letfn* [1 (fn [] 1)] 1)",
        "(letfn* [a/f (fn [] 1)] 1)",
        "(letfn* [f 1] 1)",
        "(letfn* [f (fn)] 1)",
        "(letfn* [f (fn g)] 1)",
        "(letfn* [f (my/fn [] 1)] 1)",
        "(letfn*)",
    ] {
        assert_eq!(expanded(source), None, "{source}");
    }
}

/// Reads `source`, a `letfn*` call, and returns its diagnostic code, message and
/// span text.
fn star_diagnostic(source: &str) -> (String, String, String) {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    let diagnostic = star_error(&items[1..], form.span);
    let span = diagnostic.span.expect("span");
    let text = source[span.start as usize..span.end as usize].to_string();
    (diagnostic.code.to_string(), diagnostic.message, text)
}

#[test]
fn malformed_letfn_star_is_e0115_at_the_offending_form() {
    for (source, message, text) in [
        ("(letfn*)", "letfn* requer vetor de bindings", "(letfn*)"),
        (
            "(letfn* (f (fn [] 1)) 1)",
            "letfn* requer vetor de bindings",
            "(f (fn [] 1))",
        ),
        ("(letfn* [f] 1)", "letfn*: bindings em pares", "[f]"),
        (
            "(letfn* [1 (fn [] 1)] 1)",
            "letfn*: o nome deve ser um símbolo sem namespace",
            "1",
        ),
        (
            "(letfn* [a/f (fn [] 1)] 1)",
            "letfn*: o nome deve ser um símbolo sem namespace",
            "a/f",
        ),
        (
            "(letfn* [f 1] 1)",
            "letfn*: o valor de `f` deve ser uma forma (fn ...)",
            "1",
        ),
        (
            "(letfn* [f (fn g)] 1)",
            "letfn*: o valor de `f` deve ser uma forma (fn ...)",
            "(fn g)",
        ),
    ] {
        assert_eq!(
            star_diagnostic(source),
            ("E0115".to_string(), message.to_string(), text.to_string()),
            "{source}"
        );
    }
}

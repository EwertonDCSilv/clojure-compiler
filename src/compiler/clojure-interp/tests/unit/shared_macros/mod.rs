//! Unit tests for shared_macros.rs.

use crate::Interp;
use clojure_value::Value;

/// The printed value of `source` evaluated by a fresh interpreter with the core.
fn eval(source: &str) -> String {
    let mut it = Interp::with_core().expect("core");
    clojure_value::pr_str(&it.eval_source("t.clj", source).expect("evaluates"))
}

#[test]
fn case_dispatches_on_constants_lists_and_default() {
    assert_eq!(eval("(case 2 1 :one 2 :two :other)"), ":two");
    assert_eq!(eval("(case 'b (a b) :ab :other)"), ":ab");
    assert_eq!(eval("(case \"s\" \"s\" :str :other)"), ":str");
    assert_eq!(eval("(case nil nil :nil :other)"), ":nil");
    assert_eq!(eval("(case 9 1 :one :other)"), ":other");
}

#[test]
fn case_evaluates_the_tested_expression_once() {
    assert_eq!(
        eval("(let [n (atom 0)] (case (swap! n inc) 1 :a 2 :b) @n)"),
        "1"
    );
}

#[test]
fn case_without_a_match_throws_the_jvm_message() {
    assert_eq!(
        eval("(try (case 2 1 :one) (catch Exception e (ex-message e)))"),
        "\"No matching clause: 2\""
    );
}

#[test]
fn malformed_case_is_an_error() {
    let mut it = Interp::with_core().expect("core");
    let error = it.eval_source("t.clj", "(case)").unwrap_err();
    assert_eq!(error.msg, "case: chamada malformada");
    assert!(matches!(it.eval_source("t.clj", "1"), Ok(Value::Int(1))));
}

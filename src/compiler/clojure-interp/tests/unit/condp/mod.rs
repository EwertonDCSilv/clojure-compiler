//! Unit tests for the build-time `condp` macro.

use crate::Interp;
use clojure_value::{pr_str, Value};

fn eval(source: &str) -> Result<Value, String> {
    let mut it = Interp::with_core().expect("core");
    it.eval_source("test", source).map_err(|e| e.msg)
}

fn printed(source: &str) -> String {
    pr_str(&eval(source).expect("evaluates"))
}

#[test]
fn clauses_are_tested_in_order_with_a_default() {
    assert_eq!(printed("(condp = 2 1 :um 2 :dois :outro)"), ":dois");
    assert_eq!(printed("(condp = 9 1 :um :outro)"), ":outro");
    assert_eq!(
        printed("(clojure.core/condp < 5 10 :big 1 :small)"),
        ":small"
    );
}

#[test]
fn arrow_clauses_pass_the_predicate_result() {
    let source = "(condp some [1 2 3] #{0 6} :>> inc #{1 2} :>> (fn [x] (* x 10)))";
    assert_eq!(printed(source), "10");
}

#[test]
fn pred_and_expr_are_evaluated_once() {
    let source = "(def n (atom 0)) \
                  (condp (do (swap! n inc) =) (do (swap! n inc) 3) 1 :a 2 :b 3 :c) \
                  @n";
    assert_eq!(printed(source), "2");
}

#[test]
fn no_matching_clause_is_an_error_with_the_jvm_message() {
    assert_eq!(
        eval("(condp = 9 1 :um)").unwrap_err(),
        "No matching clause: 9"
    );
    assert_eq!(
        eval("(condp = \"x\")").unwrap_err(),
        "No matching clause: x"
    );
    assert!(eval("(condp =)").unwrap_err().contains("condp requer"));
}

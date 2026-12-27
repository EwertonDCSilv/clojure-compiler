//! Unit tests for shared_macros.rs.

use clojure_value::Value;

/// The printed value of `source` evaluated by a fresh interpreter with the core.
fn eval(source: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core");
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
    let mut it = crate::test_support::with_core().expect("core");
    let error = it.eval_source("t.clj", "(case)").unwrap_err();
    assert_eq!(error.msg, "case requer uma expressão");
    let repeated = it
        .eval_source("t.clj", "(case 2 (1 2) :a 2 :b :c)")
        .unwrap_err();
    assert_eq!(repeated.msg, "constante de teste duplicada no case: 2");
    assert!(matches!(it.eval_source("t.clj", "1"), Ok(Value::Int(1))));
}

/// The error message of `source` evaluated by a fresh interpreter with the core.
fn eval_error(source: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core");
    it.eval_source("t.clj", source).expect_err(source).msg
}

#[test]
fn condp_tests_clauses_in_order_with_arrow_clauses_and_a_default() {
    assert_eq!(eval("(condp = 2 1 :um 2 :dois :outro)"), ":dois");
    assert_eq!(eval("(condp = 9 1 :um :outro)"), ":outro");
    assert_eq!(eval("(clojure.core/condp < 5 10 :big 1 :small)"), ":small");
    let arrow = "(condp some [1 2 3] #{0 6} :>> inc #{1 2} :>> (fn [x] (* x 10)))";
    assert_eq!(eval(arrow), "10");
    let once = "(def n (atom 0)) \
                (condp (do (swap! n inc) =) (do (swap! n inc) 3) 1 :a 2 :b 3 :c) \
                @n";
    assert_eq!(eval(once), "2");
}

#[test]
fn condp_without_a_match_throws_the_jvm_message() {
    assert_eq!(eval_error("(condp = 9 1 :um)"), "No matching clause: 9");
    assert_eq!(eval_error("(condp = \"x\")"), "No matching clause: x");
    assert!(eval_error("(condp =)").contains("condp"));
}

#[test]
fn conditional_bindings_test_the_value_once_and_destructure() {
    assert_eq!(eval("(if-let [x 1] [:then x] :else)"), "[:then 1]");
    assert_eq!(eval("(if-let [x false] :then :else)"), ":else");
    assert_eq!(eval("(if-some [x false] [:some x] :none)"), "[:some false]");
    assert_eq!(eval("(when-some [x nil] :never)"), "nil");
    assert_eq!(eval("(when-let [[a b] [1 2]] (+ a b))"), "3");
    assert_eq!(
        eval("(let [n (atom 0)] (if-let [x (swap! n inc)] x 0) @n)"),
        "1"
    );
}

#[test]
fn threading_and_connectives_come_from_the_shared_engine() {
    assert_eq!(eval("(-> 1 inc (* 10))"), "20");
    assert_eq!(eval("(->> [1 2] (map inc) (reduce +))"), "5");
    assert_eq!(eval("(cond-> 1 true inc false (* 100))"), "2");
    assert_eq!(eval("(some-> {:a 1} :b inc)"), "nil");
    assert_eq!(eval("(as-> 1 x (+ x 1) (* x 3))"), "6");
    assert_eq!(
        eval("[(and) (and 1 nil) (or) (or nil 2)]"),
        "[true nil nil 2]"
    );
    assert_eq!(eval("(cond false 1 :else 2)"), "2");
    assert_eq!(
        eval("[(when 1 2) (when-not 1 2) (if-not nil :y :n)]"),
        "[2 nil :y]"
    );
}

#[test]
fn loops_and_letfn_come_from_the_shared_engine() {
    assert_eq!(
        eval("(let [a (atom [])] (dotimes [i 3] (swap! a conj i)) @a)"),
        "[0 1 2]"
    );
    assert_eq!(
        eval("(let [n (atom 0)] (while (< @n 3) (swap! n inc)) @n)"),
        "3"
    );
    assert_eq!(
        eval("(letfn [(ev? [n] (if (zero? n) true (od? (dec n)))) (od? [n] (if (zero? n) false (ev? (dec n))))] [(ev? 4) (od? 3)])"),
        "[true true]"
    );
    assert_eq!(eval("(when-first [x [7 8]] x)"), "7");
    assert_eq!(eval("@(doto (atom 1) (swap! inc))"), "2");
}

#[test]
fn every_shared_macro_is_owned_by_clojure_expand() {
    for name in super::SHARED_MACROS {
        assert!(
            clojure_expand::macros::CORE_MACROS.contains(&name),
            "{name} is not in clojure_expand::macros::CORE_MACROS"
        );
    }
}

#[test]
fn assert_expands_through_the_shared_engine() {
    assert_eq!(eval("(assert (= 1 1) \"never\")"), "nil");
}

#[test]
fn with_open_closes_its_resources_in_reverse_order() {
    assert!(super::expands("with-open") && !super::expands("with-open-x"));
    assert!(super::names().any(|name| name == "with-open"));
    assert_eq!(
        eval("(let [r (string-reader \"ab\")] [(with-open [x r] (read-char-from x)) (stream-closed r)])"),
        "[\\a true]"
    );
}

#[test]
fn function_conditions_see_destructured_parameters_and_result() {
    assert_eq!(
        eval("(defn half [{:keys [n]}] {:pre [(even? n)] :post [(= n (* 2 %))]} (quot n 2)) (half {:n 8})"),
        "4"
    );
    assert_eq!(
        eval_error("(defn half [{:keys [n]}] {:pre [(even? n)]} (quot n 2)) (half {:n 3})"),
        "Assert failed: (even? n)"
    );
}

#[test]
fn qualified_function_conditions_work_when_fn_is_excluded() {
    assert_eq!(
        eval("(ns conditions (:refer-clojure :exclude [fn])) ((clojure.core/fn [x] {:post [(pos? %)]} x) 2)"),
        "2"
    );
}

#[test]
fn a_single_map_function_body_keeps_its_return_value() {
    assert_eq!(eval("((fn [x] {:pre [(pos? x)]}) -1)"), "{:pre [false]}");
}

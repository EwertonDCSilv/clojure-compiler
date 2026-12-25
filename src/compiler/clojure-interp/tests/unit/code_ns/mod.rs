//! Unit tests for code_ns.rs: unqualified globals resolve in the namespace
//! of the function that holds them.

/// The printed value of `source`, evaluated in a fresh interpreter.
fn printed(source: &str) -> Result<String, String> {
    let mut interp = crate::test_support::with_core().expect("core");
    interp
        .eval_source("t.clj", source)
        .map(|value| clojure_value::pr_str(&value))
        .map_err(|error| error.msg)
}

#[test]
fn a_function_prefers_its_own_namespace_definition() {
    let source = "(ns a) (def x :a) (defn get-x [] x) (ns b) (def x :b) [(a/get-x) x]";
    assert_eq!(printed(source).unwrap(), "[:a :b]");
}

#[test]
fn a_function_refers_names_of_its_namespace_while_another_is_current() {
    let source = "(ns a (:require [clojure.string :refer [upper-case]])) \
                  (defn up [s] (upper-case s)) (ns b) (a/up \"x\")";
    assert_eq!(printed(source).unwrap(), "\"X\"");
}

#[test]
fn an_excluded_core_name_reaches_the_name_defined_last() {
    let source = "(ns r) (defn inc [x] :r) \
                  (ns a (:refer-clojure :exclude [inc])) (defn f [] (inc 1)) (ns b) (a/f)";
    assert_eq!(printed(source).unwrap(), ":r");
}

#[test]
fn a_closure_created_in_a_function_keeps_its_namespace() {
    let source = "(ns a) (def k 1) (defn adder [] (fn [y] (+ k y))) \
                  (ns b) (def k 100) ((a/adder) 2)";
    assert_eq!(printed(source).unwrap(), "3");
}

#[test]
fn eval_inside_a_function_resolves_in_the_current_namespace() {
    let source = "(ns a) (def k :a) (defn ev [] (eval 'k)) (ns b) (def k :b) (a/ev)";
    assert_eq!(printed(source).unwrap(), ":b");
}

#[test]
fn a_recur_with_another_arity_is_rejected() {
    let error = printed("((fn [a] (recur 1 2)) 0)").unwrap_err();
    assert_eq!(error, "recur com aridade incompatível: 2 args");
}

#[test]
fn a_call_with_no_matching_arity_names_the_function() {
    let error = printed("(defn one [a] a) (one)").unwrap_err();
    assert_eq!(error, "aridade errada: one recebeu 0 args");
}

#[test]
fn defining_a_core_name_updates_its_core_entry() {
    let mut interp = crate::test_support::with_core().expect("core");
    interp.define("*assert*", clojure_value::Value::Bool(false));
    let value = interp
        .eval_source("t.clj", "(ns q) (defn f [] *assert*) (f)")
        .unwrap();
    assert_eq!(value, clojure_value::Value::Bool(false));
}

#[test]
fn an_ns_form_in_a_function_body_moves_the_rest_of_the_body() {
    let source = "(defn body [] (ns m) (defn drop [] :m-drop) (defn f [] (drop)) (f)) \
                  (def result (body)) (ns user) [result (m/f) (drop 1 [1 2])]";
    assert_eq!(printed(source).unwrap(), "[:m-drop :m-drop (2)]");
}

#[test]
fn a_core_function_expands_and_while_a_namespace_excludes_it() {
    // clojure.spec.alpha excludes `and` and defines its own (#1255).
    let mut interp = crate::test_support::with_core().expect("core");
    let source = "(ns r (:refer-clojure :exclude [and]) (:require [clojure.walk :as walk]))
                  (defmacro and [& xs] :spec-and)
                  [(walk/postwalk identity '{:a [1 {:b 2}]}) (and 1 2) (clojure.core/and 1 2)]";
    let value = interp.eval_file("t.clj", source).expect("eval");
    assert_eq!(
        clojure_value::pr_str(&value),
        "[{:a [1 {:b 2}]} :spec-and 2]"
    );
}

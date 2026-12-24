//! Unit tests for expansion_state.rs.

use crate::{form_to_value, value_to_form, EvalError, Interp};
use clojure_syntax::Form;
use clojure_value::{pr_str, Value};

fn eval(src: &str) -> Result<Value, EvalError> {
    let mut it = Interp::with_core().expect("core deve carregar");
    it.eval_source("test", src)
}

fn printed(src: &str) -> String {
    pr_str(&eval(src).expect("deve avaliar"))
}

#[test]
fn metadata_survives_with_meta_vary_meta_and_quote() {
    assert_eq!(printed("(meta (with-meta [1] {:a 1}))"), "{:a 1}");
    assert_eq!(printed("(meta (vary-meta 'x assoc :k 2))"), "{:k 2}");
    assert_eq!(
        printed("(meta (with-meta (with-meta [1] {:a 1}) nil))"),
        "nil"
    );
    assert_eq!(printed("(= [1] (with-meta [1] {:a 1}))"), "true");
    assert_eq!(printed("(count (with-meta [1 2] {:a 1}))"), "2");
    assert_eq!(printed("(meta '^:m (f))"), "{:m true}");
    assert_eq!(printed("(meta '^String s)"), "{:tag String}");
    assert_eq!(printed("(meta (with-meta 1 {:a 1}))"), "nil");
    assert!(eval("(with-meta [1] 2)").is_err());
}

#[test]
fn list_and_vector_elements_keep_their_metadata() {
    assert_eq!(
        printed("(meta (first (list (with-meta 'a {:x 1}))))"),
        "{:x 1}"
    );
    assert_eq!(
        printed("(meta (second (vector 0 (vary-meta 'a assoc :x 1))))"),
        "{:x 1}"
    );
    assert_eq!(
        printed("(meta (second `(f ~(vary-meta 'a assoc :test 1))))"),
        "{:test 1}"
    );
    assert_eq!(printed("(count (list (with-meta [1] {:a 1}) 2))"), "2");
}

#[test]
fn atoms_hold_the_values_swap_and_reset_store() {
    assert_eq!(
        printed("(let [a (atom 1)] (swap! a + 2) (swap! a * 10) @a)"),
        "30"
    );
    assert_eq!(
        printed("(let [a (atom 1)] [(reset! a 5) (deref a)])"),
        "[5 5]"
    );
    assert_eq!(
        printed("(let [a (atom (with-meta [] {:m 1}))] (meta @a))"),
        "{:m 1}"
    );
    assert!(eval("(deref 1)").is_err());
}

#[test]
fn binding_rebinds_globals_and_restores_them_after_failures() {
    let mut it = Interp::with_core().expect("core deve carregar");
    let value = it
        .eval_source(
            "test",
            "(def ^:dynamic *d* 1) (defn d [] *d*) [(binding [*d* 2] (d)) (d)]",
        )
        .expect("deve avaliar");
    assert_eq!(pr_str(&value), "[2 1]");
    assert!(it
        .eval_source("test", "(binding [*d* 3] (deref 1))")
        .is_err());
    assert_eq!(pr_str(&it.eval_source("test", "*d*").unwrap()), "1");
    let error = eval("(binding [*missing* 1] 2)").unwrap_err();
    assert!(error.msg.contains("*missing*"), "{}", error.msg);
    assert!(eval("(binding [*d*] 2)").is_err());
}

#[test]
fn assert_and_resolve_follow_the_jvm() {
    assert_eq!(printed("(assert (= 1 1) \"never\")"), "nil");
    let error = eval("(assert (pos? -1) \"x must be positive\")").unwrap_err();
    assert_eq!(error.msg, "Assert failed: x must be positive\n(pos? -1)");
    assert_eq!(
        eval("(assert false)").unwrap_err().msg,
        "Assert failed: false"
    );
    assert_eq!(printed("(if (resolve 'inc) :found :missing)"), ":found");
    assert_eq!(printed("(resolve 'no-such-name)"), "nil");
    assert_eq!(printed("(:minor *clojure-version*)"), "12");
}

#[test]
fn metadata_round_trips_through_forms() {
    let form = clojure_reader::read_all(0, "^:m [1 ^{:k 2} (f)]")
        .unwrap()
        .remove(0);
    let value = form_to_value(&form);
    let back = value_to_form(&value, form.span).unwrap();
    assert!(matches!(back.node, Form::Meta { .. }));
    assert_eq!(pr_str(&form_to_value(&back)), pr_str(&value));
    assert_eq!(pr_str(&form_to_value(&back).meta()), "{:m true}");
    assert!(value_to_form(&eval("(atom 1)").unwrap(), form.span).is_err());
}

#[test]
fn with_out_str_returns_the_body_output_and_keeps_it_out_of_the_program() {
    let mut it = Interp::with_core().expect("core deve carregar");
    let value = it
        .eval_source("test", "(print \"a\") (with-out-str (prn 1) (print \"b\"))")
        .expect("deve avaliar");
    assert_eq!(pr_str(&value), "\"1\\nb\"");
    assert_eq!(it.take_output(), "a");
    assert_eq!(printed("(with-out-str)"), "\"\"");
}

#[test]
fn with_out_str_discards_the_body_output_when_the_body_throws() {
    let mut it = Interp::with_core().expect("core deve carregar");
    let caught = it
        .eval_source(
            "test",
            "(try (with-out-str (print \"lost\") (throw (ex-info \"x\" {}))) \
             (catch Exception e :caught))",
        )
        .expect("deve avaliar");
    assert_eq!(pr_str(&caught), ":caught");
    assert_eq!(it.take_output(), "");
}

/// Evaluates `src` in an interpreter told that the compiled core defines
/// `compiled`.
fn printed_with_compiled_core(compiled: &[&str], src: &str) -> String {
    let mut it = Interp::with_core().expect("core deve carregar");
    let names: std::collections::HashSet<String> =
        compiled.iter().map(|name| name.to_string()).collect();
    it.declare_compiled_core(names);
    pr_str(&it.eval_source("test", src).expect("deve avaliar"))
}

#[test]
fn resolve_finds_functions_only_the_compiled_core_defines() {
    let core = ["hash-unordered-coll"];
    let resolve = |src| printed_with_compiled_core(&core, src);
    assert_eq!(
        resolve("(resolve 'clojure.core/hash-unordered-coll)"),
        "clojure.core/hash-unordered-coll"
    );
    assert_eq!(
        resolve("(resolve 'hash-unordered-coll)"),
        "clojure.core/hash-unordered-coll"
    );
    assert_eq!(
        resolve("(ns-resolve 'user 'hash-unordered-coll)"),
        "clojure.core/hash-unordered-coll"
    );
    assert_eq!(resolve("(resolve 'clojure.core/missing-fn)"), "nil");
    assert_eq!(resolve("(resolve 'other.ns/hash-unordered-coll)"), "nil");
    assert_eq!(resolve("(some? (resolve 'inc))"), "true");
    assert_eq!(printed("(resolve 'hash-unordered-coll)"), "nil");
}

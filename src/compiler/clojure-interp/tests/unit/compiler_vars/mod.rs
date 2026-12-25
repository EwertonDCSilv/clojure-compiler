//! Unit tests for compiler_vars.rs.

use clojure_value::pr_str;

/// The printed value of `source`, or the error message.
fn eval(source: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core");
    match it.eval_source("t.clj", source) {
        Ok(value) => pr_str(&value),
        Err(error) => error.msg,
    }
}

#[test]
fn compiler_vars_have_the_jvm_defaults() {
    assert_eq!(
        eval("[*warn-on-reflection* *unchecked-math* *assert*]"),
        "[false false true]"
    );
}

#[test]
fn set_changes_a_compiler_var_and_returns_the_value() {
    assert_eq!(
        eval("[(set! *warn-on-reflection* true) *warn-on-reflection*]"),
        "[true true]"
    );
    assert_eq!(
        eval("(set! *unchecked-math* :warn-on-boxed)"),
        ":warn-on-boxed"
    );
}

#[test]
fn set_of_a_bound_global_lasts_until_the_binding_ends() {
    assert_eq!(
        eval("(def ^:dynamic d 0) [(binding [d 1] (set! d 2) d) d]"),
        "[2 0]"
    );
}

#[test]
fn set_of_an_unbound_root_fails_with_the_jvm_message() {
    assert_eq!(
        eval("(def d 0) (set! d 1)"),
        "Can't change/establish root binding of: d with set"
    );
    assert_eq!(
        eval("(try (set! nope 1) (catch Exception e (ex-message e)))"),
        "\"Can't change/establish root binding of: nope with set\""
    );
}

#[test]
fn malformed_set_is_an_error() {
    assert_eq!(eval("(set! *assert*)"), "set! requer alvo e valor");
    assert_eq!(
        eval("(set! (.-x o) 1)"),
        "set! requer um símbolo no bootstrap"
    );
}

#[test]
fn set_of_a_registered_member_place_calls_its_one_argument_form() {
    assert_eq!(
        eval("(defn g [x] x) (set! (.__methodImplCache g) :cache)"),
        ":cache"
    );
    assert!(eval("(set! (.length \"s\") 1)").contains("set! requer um símbolo"));
}

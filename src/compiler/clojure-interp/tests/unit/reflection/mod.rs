//! Unit tests for expansion_state/reflection.rs.

use crate::{EvalError, Interp};
use clojure_value::{pr_str, Value};

fn eval(src: &str) -> Result<Value, EvalError> {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.eval_source("test", src)
}

fn printed(src: &str) -> String {
    pr_str(&eval(src).expect("deve avaliar"))
}

#[test]
fn eval_evaluates_data_in_the_global_environment() {
    assert_eq!(printed("(eval '(+ 1 2))"), "3");
    assert_eq!(printed("(let [x 5] (eval (list 'inc x)))"), "6");
    assert_eq!(printed("(clojure.core/eval [:a '(str 1)])"), "[:a \"1\"]");
    let error = eval("(let [y 1] (eval 'y))").unwrap_err();
    assert!(
        error.msg.contains("símbolo não resolvido: y"),
        "{}",
        error.msg
    );
    assert!(eval("(eval)").is_err());
}

#[test]
fn macroexpand_expands_bootstrap_macros_and_leaves_unknown_calls() {
    assert_eq!(printed("(macroexpand-1 '(when a b))"), "(if a (do b))");
    assert_eq!(
        printed("(macroexpand-1 '(clojure.core/let [x 1] x))"),
        "(let* [x 1] x)"
    );
    assert_eq!(printed("(macroexpand '(-> a (when b)))"), "(if a (do b))");
    assert_eq!(printed("(macroexpand-1 '(user-macro 1))"), "(user-macro 1)");
    assert_eq!(
        printed("(macroexpand-1 '(other.ns/when 1))"),
        "(other.ns/when 1)"
    );
    assert_eq!(printed("[(macroexpand 'x) (macroexpand-1 ())]"), "[x ()]");
}

/// An interpreter with the user macro `twice`, registered as `twice` and
/// `lib/twice`, in a namespace that aliases `lib` as `l` and refers `twice`
/// from `lib` and `other`.
fn with_user_macro() -> Interp {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    let twice = it
        .eval_source("test", "(fn [&form &env x] (list '* 2 x))")
        .expect("macro fn");
    it.define_macro("lib/twice", twice.clone());
    it.define_macro("other/thrice", twice);
    it.eval_source(
        "test",
        "(ns m (:require [lib :as l] [other :refer [thrice]]))",
    )
    .expect("ns");
    it
}

#[test]
fn macroexpand_calls_registered_user_macros_by_alias_name_or_referral() {
    let mut it = with_user_macro();
    let mut printed = |src: &str| pr_str(&it.eval_source("test", src).expect("deve avaliar"));
    assert_eq!(printed("(macroexpand-1 '(l/twice 3))"), "(* 2 3)");
    assert_eq!(printed("(macroexpand '(lib/twice 4))"), "(* 2 4)");
    assert_eq!(printed("(macroexpand-1 '(thrice 5))"), "(* 2 5)");
    assert_eq!(printed("(macroexpand-1 '(twice 6))"), "(twice 6)");
    assert_eq!(
        printed("(macroexpand-1 '(when (l/twice 1) 2))"),
        "(if (l/twice 1) (do 2))"
    );
}

#[test]
fn a_user_macro_returning_a_function_fails_macroexpand() {
    let mut it = with_user_macro();
    let bad = it.eval_source("test", "(fn [&form &env] inc)").expect("fn");
    it.define_macro("bad", bad);
    let error = it.eval_source("test", "(macroexpand '(bad))").unwrap_err();
    assert!(!error.msg.is_empty());
}

#[test]
fn ns_resolve_finds_qualified_and_referred_globals() {
    assert_eq!(printed("(some? (ns-resolve 'clojure.core 'inc))"), "true");
    assert_eq!(
        printed("(some? (ns-resolve 'user 'clojure.core/map))"),
        "true"
    );
    assert_eq!(printed("(ns-resolve 'clojure.core 'no-such)"), "nil");
    assert!(eval("(ns-resolve 'clojure.core)").is_err());
    assert!(eval("(ns-resolve \"clojure.core\" 'inc)").is_err());
}

#[test]
fn instance_and_class_take_class_names() {
    assert_eq!(printed("[(instance? String \"a\") (instance? java.lang.Long 1) (instance? Exception (ex-info \"m\" {}))]"), "[true true true]");
    assert_eq!(
        printed("[(instance? RuntimeException (Exception. \"m\")) (instance? Object nil)]"),
        "[false false]"
    );
    assert_eq!(
        printed("[(class? Long) (class? 'Long) (class? clojure.lang.IFn)]"),
        "[true false true]"
    );
    let error = eval("(instance? NoSuchClass 1)").unwrap_err();
    assert!(
        error
            .msg
            .contains("classe desconhecida no bootstrap: NoSuchClass"),
        "{}",
        error.msg
    );
    assert!(eval("(instance? \"String\" 1)").is_err());
    assert!(eval("(class? no-such-symbol)").is_err());
}

#[test]
fn ns_aliases_lists_the_current_require_aliases_sorted() {
    let mut it = crate::test_support::with_core().expect("core");
    let source = "(ns t (:require [clojure.walk :as w] [clojure.string :as s])) (ns-aliases *ns*)";
    let value = it.eval_source("t.clj", source).expect("evaluates");
    assert_eq!(
        clojure_value::pr_str(&value),
        "{s clojure.string, w clojure.walk}"
    );
    let error = it.eval_source("t.clj", "(ns-aliases)").unwrap_err();
    assert_eq!(error.msg, "ns-aliases requer 1 argumento");
}

#[test]
fn resolve_returns_the_class_of_a_declared_type_and_of_a_known_class() {
    let mut interp = crate::test_support::with_core().expect("core");
    interp.eval_source("t", "(ns my-app.core)").expect("ns");
    interp.declare_type_class("Rec");
    let value = interp
        .eval_source("t", "[(resolve 'Rec) (resolve 'String) (resolve 'NoSuch) (class? (resolve 'Rec)) (class? (resolve 'String)) (class? (resolve 'inc)) (class? 'nothing)]")
        .expect("resolve");
    assert_eq!(
        pr_str(&value),
        "[my_app.core.Rec java.lang.String nil true true false false]"
    );
}

#[test]
fn a_declared_type_is_a_class_only_in_its_namespace() {
    let mut interp = crate::test_support::with_core().expect("core");
    interp.eval_source("t", "(ns a.b)").expect("ns");
    interp.declare_type_class("Rec");
    interp.eval_source("t", "(ns c.d)").expect("ns");
    let value = interp.eval_source("t", "(resolve 'Rec)").expect("resolve");
    assert_eq!(pr_str(&value), "nil");
}

#[test]
fn a_function_of_another_namespace_resolves_a_type_of_the_current_one() {
    let mut interp = crate::test_support::with_core().expect("core");
    interp
        .eval_source(
            "t",
            "(ns lib.k) (defn kind-of [s] (let [r (resolve s)] [r (class? r)]))",
        )
        .expect("lib");
    interp.eval_source("t", "(ns my-app.core)").expect("ns");
    interp.declare_type_class("Oops");
    let value = interp
        .eval_source("t", "(lib.k/kind-of 'Oops)")
        .expect("call");
    assert_eq!(pr_str(&value), "[my_app.core.Oops true]");
}

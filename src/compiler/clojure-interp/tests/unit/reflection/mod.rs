//! Unit tests for expansion_state/reflection.rs.

use crate::{EvalError, Interp};
use clojure_value::{pr_str, Value};

fn eval(src: &str) -> Result<Value, EvalError> {
    let mut it = Interp::with_core().expect("core deve carregar");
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
fn macroexpand_expands_only_bootstrap_macros() {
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

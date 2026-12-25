//! Unit tests for literals.rs: runtime-duplicate keys of map and set
//! literals throw as on the JVM.

use clojure_value::pr_str;

fn printed(src: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    pr_str(&it.eval_source("test", src).expect("deve avaliar"))
}

fn caught(literal: &str) -> String {
    printed(&format!(
        "(let [x 1 y 1 s \"s\" n nil] \
         (try {literal} (catch IllegalArgumentException e (ex-message e))))"
    ))
}

#[test]
fn distinct_keys_evaluate_in_order() {
    assert_eq!(
        printed("(let [x 1 y 2] [{x :a y :b} #{x y}])"),
        "[{1 :a, 2 :b} #{1 2}]"
    );
    assert_eq!(printed("(let [x 1] (count {x 1 2 2 :c 3}))"), "3");
}

#[test]
fn equal_keys_throw_duplicate_key() {
    assert_eq!(caught("{x :a y :b}"), "\"Duplicate key: 1\"");
    assert_eq!(caught("{s 1 (str \"s\") 2}"), "\"Duplicate key: s\"");
    assert_eq!(caught("{n 1 nil 2}"), "\"Duplicate key: null\"");
    assert_eq!(caught("#{x y}"), "\"Duplicate key: 1\"");
    assert_eq!(caught("#{:k (keyword \"k\")}"), "\"Duplicate key: :k\"");
    assert_eq!(
        caught("{[1] :v (vec (list 1)) :w}"),
        "\"Duplicate key: [1]\""
    );
}

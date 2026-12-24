//! Unit tests for walk.rs.

use clojure_value::pr_str;

/// The printed value of `source` in a fresh core interpreter.
fn eval(source: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core");
    pr_str(&it.eval_source("t.clj", source).expect("evaluates"))
}

#[test]
fn every_function_is_stored_under_its_qualified_name() {
    let it = crate::test_support::with_core().expect("core");
    for name in [
        "walk",
        "postwalk",
        "prewalk",
        "postwalk-replace",
        "prewalk-replace",
        "keywordize-keys",
        "stringify-keys",
    ] {
        assert!(
            it.get_global(&format!("clojure.walk/{name}")).is_some(),
            "{name}"
        );
    }
}

#[test]
fn postwalk_and_prewalk_rebuild_each_collection_kind() {
    assert_eq!(
        eval("(clojure.walk/postwalk (fn [x] (if (number? x) (inc x) x)) [1 {:a 2} '(3 #{4})])"),
        "[2 {:a 3} (4 #{5})]"
    );
    assert_eq!(
        eval(
            "(clojure.walk/prewalk (fn [x] (if (map? x) (dissoc x :d) x)) {:k 1 :d 2 :in {:d 3}})"
        ),
        "{:k 1, :in {}}"
    );
    assert_eq!(
        eval("(clojure.walk/walk inc (fn [xs] (apply + xs)) [1 2])"),
        "5"
    );
    assert_eq!(eval("(clojure.walk/postwalk identity 7)"), "7");
}

#[test]
fn replace_and_key_conversions_follow_the_jvm() {
    assert_eq!(
        eval("(clojure.walk/prewalk-replace {:a :b} [:a {:a :a}])"),
        "[:b {:b :b}]"
    );
    assert_eq!(
        eval("(clojure.walk/postwalk-replace {1 :one} '(1 (2 1)))"),
        "(:one (2 :one))"
    );
    assert_eq!(
        eval("(clojure.walk/keywordize-keys {\"a\" {\"b\" 1} :c 2})"),
        "{:a {:b 1}, :c 2}"
    );
    assert_eq!(
        eval("(clojure.walk/stringify-keys {:a {:b 1} \"c\" 2})"),
        "{\"a\" {\"b\" 1}, \"c\" 2}"
    );
}

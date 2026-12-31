//! Forms where the bootstrap interpreter disagreed with the JVM and the AOT
//! compiler in the parity baseline (#1521): fractional `subvec` indices, the
//! identity of a constant vector literal, `next` and `cons` over a value that
//! is not seqable, and calling a value that is not a function.

mod support;

use clojure_value::Value;

/// The `pr-str` rendering of the value of `source`.
fn printed(source: &str) -> String {
    let wrapped = format!("(pr-str (do {source}))");
    match support::with_core()
        .expect("core bootstrap")
        .eval_source("test", &wrapped)
        .expect("should evaluate")
    {
        Value::Str(text) => text.to_string(),
        other => panic!("pr-str gave {other:?}"),
    }
}

#[test]
fn subvec_truncates_fractional_indices() {
    // The JVM casts each index to an int, dropping the fraction.
    assert_eq!(
        printed("(let [v (vec (range 10))] [(subvec v 1.5 3) (subvec v 1 3.9) (subvec v 1N 3)])"),
        "[[1 2] [1 2] [1 2]]"
    );
}

#[test]
fn a_constant_vector_literal_evaluates_to_one_object() {
    // The JVM emits a literal of constants once; one that computes an item
    // is a new vector each time.
    assert_eq!(
        printed(
            "(defn ks [] [:x :y]) (defn pair [n] [:x n]) \
             [(identical? (ks) (ks)) (identical? (pair 1) (pair 1)) (= (ks) [:x :y])]"
        ),
        "[true false true]"
    );
}

#[test]
fn next_and_cons_reject_a_value_that_is_not_seqable() {
    assert_eq!(
        printed(
            "[(try (next 5) (catch IllegalArgumentException _ :illegal-argument)) \
              (try (next (cons 1 5)) (catch IllegalArgumentException _ :illegal-argument)) \
              (next nil) (next [1]) (next \"ab\")]"
        ),
        "[:illegal-argument :illegal-argument nil nil (\\b)]"
    );
}

#[test]
fn calling_a_value_that_is_not_a_function_throws_a_class_cast() {
    assert_eq!(
        printed(
            "[(try (reduce 5 0 [1]) (catch ClassCastException _ :not-a-function)) \
              (try (let [f 5] (f 1)) (catch ClassCastException _ :not-a-function))]"
        ),
        "[:not-a-function :not-a-function]"
    );
}

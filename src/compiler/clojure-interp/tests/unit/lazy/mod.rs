//! Unit tests for lazy.rs: realization, memoization and the seq steps of
//! lazy seqs and cons cells (#1198).

use crate::test_support::with_core;

/// The printed value of `source`, evaluated with the compiled tranche.
fn printed(source: &str) -> Result<String, String> {
    let mut interp = with_core().expect("core");
    let value = interp
        .eval_source("t.clj", source)
        .map_err(|error| error.msg)?;
    let value = interp.realize_value(&value).map_err(|error| error.msg)?;
    Ok(clojure_value::pr_str(&value))
}

#[test]
fn a_lazy_body_runs_once_when_first_read() {
    let source = "(def n (atom 0)) (def s (lazy-seq (swap! n inc) [1 2])) \
                  [(realized? s) @n (first s) (count s) @n (realized? s)]";
    assert_eq!(printed(source).unwrap(), "[false 0 1 2 1 true]");
}

#[test]
fn the_seq_steps_realize_only_the_cells_they_reach() {
    let source = "(def n (atom 0)) \
                  (defn nat [i] (lazy-seq (swap! n inc) (cons i (nat (inc i))))) \
                  (def xs (nat 0)) \
                  [(first xs) @n (second xs) @n (nth xs 4) @n (first (next xs)) (empty? xs)]";
    assert_eq!(printed(source).unwrap(), "[0 1 1 2 4 5 1 false]");
}

#[test]
fn infinite_seqs_feed_the_lazy_core_functions() {
    let source = "[(take 3 (iterate inc 0)) (take 2 (repeat :x)) (take 3 (cycle [1 2])) \
                   (take 2 (filter even? (iterate inc 1))) (take 2 (map inc (iterate inc 0)))]";
    assert_eq!(
        printed(source).unwrap(),
        "[(0 1 2) (:x :x) (1 2 1) (2 4) (1 2)]"
    );
}

#[test]
fn an_empty_lazy_seq_is_empty_but_not_nil() {
    let source =
        "[(lazy-seq nil) (seq (lazy-seq [])) (empty? (lazy-seq nil)) (nil? (lazy-seq nil)) \
                   (rest (lazy-seq [1])) (next (lazy-seq [1]))]";
    assert_eq!(printed(source).unwrap(), "[() nil true false () nil]");
}

#[test]
fn a_failing_body_runs_again_on_the_next_read() {
    let source = "(def n (atom 0)) \
                  (def s (lazy-seq (swap! n inc) (when (= 1 @n) (throw (ex-info \"x\" {}))) [7])) \
                  [(try (first s) (catch Exception _ :thrown)) (first s) @n]";
    assert_eq!(printed(source).unwrap(), "[:thrown 7 2]");
}

#[test]
fn cons_and_conj_keep_a_lazy_tail_pending() {
    let source = "(def s (lazy-seq [2])) (def c (cons 1 s)) (def d (conj s 0)) \
                  [(realized? s) (seq? c) (sequential? d) (coll? c) (list? c) c d (realized? s)]";
    assert_eq!(
        printed(source).unwrap(),
        "[false true true true false (1 2) (0 2) false]"
    );
}

#[test]
fn printing_and_equality_realize_nested_lazy_seqs() {
    let source = "[(pr-str [(lazy-seq [1]) {:k (lazy-seq [2])}]) (= [1 2] (lazy-seq [1 2])) \
                   (= (list (lazy-seq [1])) [[1]])]";
    assert_eq!(printed(source).unwrap(), "[\"[(1) {:k (2)}]\" true true]");
}

#[test]
fn apply_and_destructuring_read_lazy_seqs() {
    let source = "(let [[a b & more] (iterate inc 10)] [a b (first more) (apply + (take 3 (iterate inc 1)))])";
    assert_eq!(printed(source).unwrap(), "[10 11 12 6]");
}

#[test]
fn a_lazy_body_that_is_not_seqable_fails_when_read() {
    let error = printed("(first (lazy-seq 5))").unwrap_err();
    assert!(error.contains("não é sequenciável"), "{error}");
}

#[test]
fn next_of_iterate_leaves_the_next_item_uncomputed() {
    let source = "(def seen (atom [])) \
                  (def xs (iterate (fn [x] (swap! seen conj x) (inc x)) 30)) (def tail (next xs)) \
                  [@seen (realized? xs) (realized? tail) (seq? (seq tail)) (empty? tail) @seen \
                   (nth tail 1) @seen (realized? tail)]";
    assert_eq!(
        printed(source).unwrap(),
        "[[] true false true false [] 32 [30 31] true]"
    );
}

#[test]
fn map_constructors_realize_keys_and_items_but_not_values() {
    let source = "(def m (hash-map :a (iterate inc 0) (lazy-seq [1]) 2)) \
                  [(count m) (get m [1]) (first (:a m)) (count (hash-set () [] (lazy-seq nil))) \
                   (get (assoc {} (lazy-seq [3]) :v) [3])]";
    assert_eq!(printed(source).unwrap(), "[2 2 0 1 :v]");
}

#[test]
fn take_while_of_an_infinite_iterate_stays_lazy() {
    let source = "(first (drop-while #(< % 8) (take-while #(< % 20) (iterate inc 0))))";
    assert_eq!(printed(source).unwrap(), "8");
}

#[test]
fn protocols_prefer_a_lazy_seq_extension_to_the_iseq_one() {
    let source = "(defprotocol K (kind [x])) \
                  (extend-protocol K clojure.lang.LazySeq (kind [_] :lazy) \
                    clojure.lang.ISeq (kind [_] :seq) Object (kind [_] :object)) \
                  (defprotocol L (listy [x])) (extend-protocol L clojure.lang.PersistentVector (listy [_] :v)) \
                  [(kind (lazy-seq [1])) (kind '(1)) (kind (cons 1 (lazy-seq nil))) (kind 1) \
                   (satisfies? L [1]) (satisfies? L (lazy-seq [1])) \
                   (instance? clojure.lang.IObj (map inc [1])) (instance? clojure.lang.ISeq (lazy-seq nil))]";
    assert_eq!(
        printed(source).unwrap(),
        "[:lazy :seq :seq :object true false true true]"
    );
}

#[test]
fn syntax_quote_keeps_the_metadata_of_an_unquoted_symbol() {
    let source = "(defn m [n] `(def ~(vary-meta n assoc :t `(f 1)) 1)) \
                  (count (:t (meta (second (m 'x)))))";
    assert_eq!(printed(source).unwrap(), "2");
    assert_eq!(
        printed("(meta (first (cons (with-meta 'a {:k 1}) nil)))").unwrap(),
        "{:k 1}"
    );
}

#[test]
fn a_lazy_body_that_returns_a_list_is_that_list_without_a_copy() {
    let source = "(def xs (list 1 2 3)) (def s (lazy-seq xs)) \
                  [(seq s) (identical? (rest (seq s)) (rest xs)) (seq (lazy-seq ()))]";
    assert_eq!(printed(source).unwrap(), "[(1 2 3) true nil]");
}

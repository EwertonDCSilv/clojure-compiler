//! Sorted maps and sets of the bootstrap interpreter (#1392), against the
//! results of Clojure/JVM 1.12.5: construction in natural and comparator
//! order, lookup, update, traversal, equality and hash with the unsorted
//! collections, metadata and the class names.

mod support;

use clojure_value::pr_str;

fn printed(source: &str) -> Result<String, String> {
    let mut interp = support::with_core().expect("core bootstrap");
    let value = interp
        .eval_source("test", source)
        .map_err(|error| error.msg)?;
    let value = interp.realize_value(&value).map_err(|error| error.msg)?;
    Ok(pr_str(&value))
}

#[test]
fn constructors_order_keys_naturally_or_by_the_comparator() {
    assert_eq!(printed("(sorted-map :b 2 :a 1)").unwrap(), "{:a 1, :b 2}");
    assert_eq!(printed("(sorted-set 3 1 2)").unwrap(), "#{1 2 3}");
    assert_eq!(
        printed("(sorted-map-by > 1 :a 3 :c 2 :b)").unwrap(),
        "{3 :c, 2 :b, 1 :a}"
    );
    assert_eq!(printed("(sorted-set-by > 1 3 2)").unwrap(), "#{3 2 1}");
    assert_eq!(printed("(sorted-map)").unwrap(), "{}");
    assert_eq!(printed("(str (sorted-map 1 2))").unwrap(), "\"{1 2}\"");
}

#[test]
fn keys_the_comparator_finds_equal_are_one_key() {
    let by_length = "(fn [a b] (compare (count a) (count b)))";
    assert_eq!(
        printed(&format!("(sorted-set-by {by_length} \"aa\" \"b\" \"cc\")")).unwrap(),
        "#{\"b\" \"aa\"}"
    );
    assert_eq!(
        printed(&format!("(sorted-map-by {by_length} \"aa\" 1 \"bb\" 2)")).unwrap(),
        "{\"aa\" 2}"
    );
}

#[test]
fn predicates_and_classes_name_the_tree_collections() {
    assert_eq!(
        printed(
            "[(sorted? (sorted-map)) (sorted? {}) (sorted? (sorted-set)) (map? (sorted-map))
              (set? (sorted-set)) (coll? (sorted-map)) (sorted? (with-meta (sorted-set) {:a 1}))]"
        )
        .unwrap(),
        "[true false true true true true true]"
    );
    assert_eq!(
        printed("[(class (sorted-map)) (class (sorted-set))]").unwrap(),
        "[clojure.lang.PersistentTreeMap clojure.lang.PersistentTreeSet]"
    );
}

#[test]
fn a_sorted_map_is_read_like_a_map() {
    assert_eq!(
        printed(
            "(let [m (sorted-map 2 :b 1 :a)]
               [(get m 1) (get m 9 :none) (m 2) (:k (sorted-map :k 3)) (contains? m 1)
                (find m 2) (count m) (keys m) (vals m) (seq m) (first m)])"
        )
        .unwrap(),
        "[:a :none :b 3 true [2 :b] 2 (1 2) (:a :b) ([1 :a] [2 :b]) [1 :a]]"
    );
    assert_eq!(
        printed("[(seq (sorted-map)) (empty? (sorted-set)) (count (sorted-set 1 1 2))]").unwrap(),
        "[nil true 2]"
    );
}

#[test]
fn updates_keep_the_order_and_the_comparator() {
    assert_eq!(
        printed("(-> (sorted-map 1 :a) (assoc 0 :z) (dissoc 1) (conj [5 :e]) (assoc 5 :f))")
            .unwrap(),
        "{0 :z, 5 :f}"
    );
    assert_eq!(
        printed("(-> (sorted-set 2 1) (conj 0) (disj 2))").unwrap(),
        "#{0 1}"
    );
    assert_eq!(
        printed("[(contains? (sorted-set 1) 1) ((sorted-set 1 2) 2) ((sorted-set 1) 5)]").unwrap(),
        "[true 2 nil]"
    );
    assert_eq!(
        printed("(assoc (empty (sorted-map-by > 1 2)) 1 1 2 2)").unwrap(),
        "{2 2, 1 1}"
    );
    assert_eq!(
        printed("[(into (sorted-map) {:b 1 :a 2}) (into (sorted-set-by >) [1 3 2])]").unwrap(),
        "[{:a 2, :b 1} #{3 2 1}]"
    );
}

#[test]
fn traversal_runs_in_key_order_both_ways() {
    assert_eq!(
        printed("[(rseq (sorted-map 1 :a 2 :b)) (rseq (sorted-set 1 2))]").unwrap(),
        "[([2 :b] [1 :a]) (2 1)]"
    );
    assert_eq!(
        printed("(reduce-kv (fn [a k v] (conj a k v)) [] (sorted-map 2 :b 1 :a))").unwrap(),
        "[1 :a 2 :b]"
    );
    assert_eq!(
        printed("[(map inc (sorted-set 2 1)) (reduce + (sorted-set 1 2 3))]").unwrap(),
        "[(2 3) 6]"
    );
}

#[test]
fn equality_and_hash_match_the_unsorted_collections() {
    assert_eq!(
        printed(
            "[(= (sorted-map 1 2) {1 2}) (= {1 2} (sorted-map 1 2)) (= (sorted-set 1) #{1})
              (= #{1} (sorted-set 1)) (= (sorted-map 1 2) (sorted-map-by > 1 2))
              (= (sorted-map 1 2) {1 3}) (= (hash (sorted-map 1 2)) (hash {1 2}))
              (= (hash (sorted-set 1 2)) (hash #{1 2})) (contains? #{(sorted-set 1)} #{1})]"
        )
        .unwrap(),
        "[true true true true true false true true true]"
    );
}

#[test]
fn metadata_and_the_comparator_member_are_kept() {
    assert_eq!(
        printed(
            "(let [m (with-meta (sorted-map-by > 1 2) {:m 1})]
               [(meta m) (meta (assoc m 3 4)) (assoc m 3 4) (= > (.comparator m))])"
        )
        .unwrap(),
        "[{:m 1} {:m 1} {3 4, 1 2} true]"
    );
}

#[test]
fn a_key_without_a_value_throws_and_functions_are_comparators() {
    assert_eq!(
        printed(
            "[(try (sorted-map :a 1 :b) (catch IllegalArgumentException e (.getMessage e)))
              (instance? java.util.Comparator compare) (instance? java.util.Comparator 1)
              (instance? clojure.lang.Sorted (sorted-set)) (instance? clojure.lang.Sorted #{})]"
        )
        .unwrap(),
        "[\"No value supplied for key: :b\" true false true false]"
    );
}

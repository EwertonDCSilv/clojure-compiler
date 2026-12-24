//! `sort` and `sort-by` of the bootstrap core (#1233), against the results of
//! Clojure/JVM 1.12.5: the default `compare` order, number and boolean
//! comparators, stability, the empty collection and incomparable items.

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
fn sort_orders_by_compare_and_returns_a_seq() {
    assert_eq!(printed("(sort [3 1 2])").unwrap(), "(1 2 3)");
    assert_eq!(
        printed("(sort [\"b\" nil \"a\"])").unwrap(),
        "(nil \"a\" \"b\")"
    );
    assert_eq!(
        printed("(sort [[1 2] [1] [0 5]])").unwrap(),
        "([1] [0 5] [1 2])"
    );
    assert_eq!(printed("(sort #{:b :a})").unwrap(), "(:a :b)");
}

#[test]
fn sort_of_an_empty_collection_is_the_empty_list() {
    assert_eq!(printed("(sort [])").unwrap(), "()");
    assert_eq!(printed("(sort nil)").unwrap(), "()");
    assert_eq!(printed("(sort > [])").unwrap(), "()");
}

#[test]
fn sort_accepts_number_and_boolean_comparators() {
    assert_eq!(printed("(sort > [3 1 2])").unwrap(), "(3 2 1)");
    assert_eq!(
        printed("(sort (fn [a b] (- b a)) [1 3 2])").unwrap(),
        "(3 2 1)"
    );
    assert_eq!(
        printed("(sort compare [\"b\" \"a\"])").unwrap(),
        "(\"a\" \"b\")"
    );
}

#[test]
fn sort_by_is_stable_and_takes_a_comparator() {
    let stable = "(sort-by :k [{:k 2 :v 1} {:k 1 :v 2} {:k 2 :v 3}])";
    assert_eq!(
        printed(stable).unwrap(),
        "({:k 1, :v 2} {:k 2, :v 1} {:k 2, :v 3})"
    );
    let reversed = "(sort-by first > [[1 :a] [3 :b] [2 :c]])";
    assert_eq!(printed(reversed).unwrap(), "([3 :b] [2 :c] [1 :a])");
    assert_eq!(
        printed("(sort-by count [\"aaa\" \"b\" \"cc\"])").unwrap(),
        "(\"b\" \"cc\" \"aaa\")"
    );
}

#[test]
fn sort_keeps_equal_items_in_input_order_across_merges() {
    let pairs = "(map second (sort-by first (map vector [1 0 1 0 1 0 1 0 1] (range 9))))";
    assert_eq!(printed(pairs).unwrap(), "(1 3 5 7 0 2 4 6 8)");
}

#[test]
fn sort_rejects_items_compare_cannot_order() {
    let error = printed("(sort [1 \"a\"])").unwrap_err();
    assert!(
        error.starts_with("compare: não é possível comparar"),
        "{error}"
    );
}

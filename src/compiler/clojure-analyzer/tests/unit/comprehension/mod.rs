//! Unit tests for comprehension.rs.

use super::*;

fn expanded(source: &str) -> Option<String> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    let Form::Symbol(name) = &items[0].node else {
        panic!("head")
    };
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    expand(&name.name, &items[1..], form.span, &mut gensym).map(|form| form.node.to_string())
}

#[test]
fn for_folds_each_level_and_reverses_the_list() {
    assert_eq!(
        expanded("(for [x xs] (f x))").unwrap(),
        "(clojure.core/reverse (clojure.core/reduce (clojure.core/fn [acc1 x] (clojure.core/conj acc1 (f x))) (clojure.core/list) xs))"
    );
    assert_eq!(
        expanded("(for [x xs y ys] [x y])").unwrap(),
        "(clojure.core/reverse (clojure.core/reduce (clojure.core/fn [acc1 x] (clojure.core/reduce (clojure.core/fn [acc2 y] (clojure.core/conj acc2 [x y])) acc1 ys)) (clojure.core/list) xs))"
    );
}

#[test]
fn modifiers_apply_in_order_to_their_level() {
    assert_eq!(
        expanded("(for [x xs :let [y (g x)] :when (p y) :while (q y)] y)").unwrap(),
        "(clojure.core/reverse (clojure.core/reduce (clojure.core/fn [acc1 x] (clojure.core/let [y (g x)] (if (p y) (if (q y) (clojure.core/conj acc1 y) (clojure.core/reduced acc1)) acc1))) (clojure.core/list) xs))"
    );
}

#[test]
fn doseq_runs_the_body_for_effect_and_returns_nil() {
    assert_eq!(
        expanded("(doseq [[k v] m] (f k) (g v))").unwrap(),
        "(do (clojure.core/reduce (clojure.core/fn [acc1 [k v]] (do (f k) (g v) acc1)) nil m) nil)"
    );
}

#[test]
fn malformed_comprehensions_stay_unexpanded() {
    for source in [
        "(for [] x)",
        "(for [x] x)",
        "(for [:when p x xs] x)",
        "(for [x xs :foo 1] x)",
        "(for [x xs] a b)",
        "(for x y)",
        "(doseq)",
        "(other [x xs] x)",
    ] {
        assert_eq!(expanded(source), None, "{source}");
    }
}

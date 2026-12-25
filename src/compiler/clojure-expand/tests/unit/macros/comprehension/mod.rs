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
fn for_levels_are_lazy_generators() {
    assert_eq!(
        expanded("(for [x xs] (f x))").unwrap(),
        "((clojure.core/fn iter__1__auto__ [s__2__auto__] (clojure.core/lazy-seq (clojure.core/loop [s__2__auto__ (clojure.core/seq s__2__auto__)] \
         (if s__2__auto__ (clojure.core/let [x (clojure.core/first s__2__auto__)] \
         (clojure.core/cons (f x) (iter__1__auto__ (clojure.core/rest s__2__auto__)))) nil)))) xs)"
    );
}

#[test]
fn an_outer_for_level_concatenates_its_inner_seq_or_skips_the_item() {
    assert_eq!(
        expanded("(for [x xs y ys] [x y])").unwrap(),
        "((clojure.core/fn iter__1__auto__ [s__2__auto__] (clojure.core/lazy-seq (clojure.core/loop [s__2__auto__ (clojure.core/seq s__2__auto__)] \
         (if s__2__auto__ (clojure.core/let [x (clojure.core/first s__2__auto__)] \
         (clojure.core/let [fs__3__auto__ (clojure.core/seq \
         ((clojure.core/fn iter__4__auto__ [s__5__auto__] (clojure.core/lazy-seq (clojure.core/loop [s__5__auto__ (clojure.core/seq s__5__auto__)] \
         (if s__5__auto__ (clojure.core/let [y (clojure.core/first s__5__auto__)] \
         (clojure.core/cons [x y] (iter__4__auto__ (clojure.core/rest s__5__auto__)))) nil)))) ys))] \
         (if fs__3__auto__ (clojure.core/concat fs__3__auto__ (iter__1__auto__ (clojure.core/rest s__2__auto__))) \
         (recur (clojure.core/next s__2__auto__))))) nil)))) xs)"
    );
}

#[test]
fn for_modifiers_apply_in_order_to_their_level() {
    assert_eq!(
        expanded("(for [x xs :let [y (g x)] :when (p y) :while (q y)] y)").unwrap(),
        "((clojure.core/fn iter__1__auto__ [s__2__auto__] (clojure.core/lazy-seq (clojure.core/loop [s__2__auto__ (clojure.core/seq s__2__auto__)] \
         (if s__2__auto__ (clojure.core/let [x (clojure.core/first s__2__auto__)] \
         (clojure.core/let [y (g x)] (if (p y) \
         (if (q y) (clojure.core/cons y (iter__1__auto__ (clojure.core/rest s__2__auto__))) nil) \
         (recur (clojure.core/next s__2__auto__))))) nil)))) xs)"
    );
}

#[test]
fn doseq_runs_the_body_for_effect_and_returns_nil() {
    assert_eq!(
        expanded("(doseq [[k v] m] (f k) (g v))").unwrap(),
        "(do (clojure.core/reduce (clojure.core/fn [acc__1__auto__ [k v]] (do (f k) (g v) acc__1__auto__)) nil m) nil)"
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

//! Unit tests for namespace.rs: `ns` referrals of other namespaces' names and
//! the top-level `require`.

use super::*;

fn referrals(ns: &str) -> Referrals {
    let forms = clojure_reader::read_all(0, ns).expect("reader");
    let Form::List(items) = &forms[0].node else {
        panic!("ns form expected");
    };
    let mut referrals = Referrals::default();
    libspecs(&items[2..])
        .iter()
        .for_each(|spec| referrals.add(spec));
    referrals
}

fn sources(referrals: &Referrals, name: &str) -> Vec<String> {
    referrals.targets(name).collect()
}

#[test]
fn refer_lists_and_only_refer_the_listed_names() {
    let r = referrals("(ns m (:require [s :refer [join]]) (:use [t :only (union)]))");
    assert_eq!(sources(&r, "join"), ["s/join"]);
    assert_eq!(sources(&r, "union"), ["t/union"]);
    assert!(sources(&r, "split").is_empty());
}

#[test]
fn refer_all_and_bare_use_refer_every_name() {
    let r = referrals("(ns m (:require [s :refer :all] [a :as x] b) (:use u [v :as w]))");
    assert_eq!(
        sources(&r, "anything"),
        ["s/anything", "u/anything", "v/anything"]
    );
}

#[test]
fn a_renamed_name_stands_for_the_original_only() {
    let r = referrals("(ns m (:require [clojure.core :refer [inc dec] :rename {dec minus-one}]))");
    assert_eq!(sources(&r, "minus-one"), ["clojure.core/dec"]);
    assert_eq!(sources(&r, "inc"), ["clojure.core/inc"]);
    assert!(sources(&r, "dec").is_empty());
    let renamed = "(ns m (:require [clojure.string :refer [upper-case] :rename {upper-case shout}])) (shout \"a\")";
    assert_eq!(printed(renamed).unwrap(), "\"A\"");
    let unselected = referrals("(ns m (:require [clojure.string :rename {upper-case shout}]))");
    assert!(sources(&unselected, "shout").is_empty());
}

#[test]
fn clauses_other_than_require_and_use_refer_nothing() {
    let r = referrals("(ns m (:import (java.util Date)) (:refer-clojure :exclude [map]))");
    assert!(sources(&r, "map").is_empty());
}

#[test]
fn a_referred_name_resolves_to_the_qualified_global_unless_defined() {
    let mut interp = crate::test_support::with_core().expect("core");
    let ns = "(ns m (:require [clojure.string :refer [join]]))";
    let joined = interp
        .eval_source("t.clj", &format!("{ns} (join \",\" [1 2])"))
        .expect("eval");
    assert_eq!(clojure_value::pr_str(&joined), "\"1,2\"");
    let defined = interp
        .eval_source("t.clj", "(defn join [& _] :own) (join 1)")
        .expect("eval");
    assert_eq!(clojure_value::pr_str(&defined), ":own");
}

#[test]
fn defonce_defines_a_name_once_per_namespace() {
    let mut interp = crate::test_support::with_core().expect("core");
    let source = "(defonce n (atom 1)) (defonce n (do (reset! n 5) (atom 9))) @n";
    let kept = interp.eval_source("t.clj", source).expect("eval");
    assert_eq!(clojure_value::pr_str(&kept), "1");
    let other = "(ns other) (defonce n 2) n";
    let redefined = interp.eval_source("t.clj", other).expect("eval");
    assert_eq!(clojure_value::pr_str(&redefined), "2");
    let error = interp
        .eval_source("t.clj", "(defonce \"x\" 1)")
        .unwrap_err();
    assert_eq!(error.msg, "defonce requer um símbolo");
}

/// The printed value of `source`, evaluated in a fresh interpreter.
fn printed(source: &str) -> Result<String, String> {
    let mut interp = crate::test_support::with_core().expect("core");
    interp
        .eval_source("t.clj", source)
        .map(|value| clojure_value::pr_str(&value))
        .map_err(|error| error.msg)
}

#[test]
fn require_records_an_alias_and_returns_nil() {
    let source = "[(require '[clojure.string :as s]) (s/upper-case \"ab\")]";
    assert_eq!(printed(source).unwrap(), "[nil \"AB\"]");
}

#[test]
fn require_refers_the_listed_names_of_several_specs() {
    let source =
        "(require '[clojure.string :refer [join]] 'clojure.walk :reload) (join \"-\" [1 2])";
    assert_eq!(printed(source).unwrap(), "\"1-2\"");
    let unlisted = "(require '[clojure.string :refer [join]]) (upper-case \"a\")";
    assert!(printed(unlisted).unwrap_err().contains("upper-case"));
}

#[test]
fn require_adds_to_the_aliases_of_the_ns_form() {
    let source = "(ns m (:require [clojure.string :as s])) \
                  (require '[clojure.walk :as w]) \
                  [(s/lower-case \"X\") (w/postwalk identity [1])]";
    assert_eq!(printed(source).unwrap(), "[\"x\" [1]]");
}

#[test]
fn require_rejects_a_libspec_without_source_form() {
    let error = printed("(require inc)").unwrap_err();
    assert!(!error.is_empty());
}

#[test]
fn a_function_resolves_names_in_the_namespace_that_defined_it() {
    let source = "(ns a) (defn total [xs] (reduce + xs)) \
                  (ns b (:refer-clojure :exclude [reduce])) (defn reduce [f xs] :b) \
                  [(a/total [1 2 3]) (reduce + [1])]";
    assert_eq!(printed(source).unwrap(), "[6 :b]");
}

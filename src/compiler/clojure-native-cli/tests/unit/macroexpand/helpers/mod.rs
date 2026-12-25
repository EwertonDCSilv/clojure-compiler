//! Unit tests for the build-time helpers of required namespaces.

use super::*;

fn read(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

fn named(source: &str) -> Vec<String> {
    let forms = read(source);
    let mut named: Vec<String> = named_namespaces(&forms, &Refs::from_forms(&forms))
        .into_iter()
        .collect();
    named.sort();
    named
}

#[test]
fn required_namespaces_are_named_by_alias_full_name_or_refer() {
    let ns = "(ns m (:require [a :as x] [b :refer [f]] c [unused :as u]))";
    assert_eq!(named(&format!("{ns} (defmacro m [] (x/g))")), ["a"]);
    assert_eq!(named(&format!("{ns} (defn h [] (f))")), ["b"]);
    assert_eq!(named(&format!("{ns} (def v {{:k [#{{c/k}}]}})")), ["c"]);
    assert_eq!(named(&format!("{ns} (def v ^{{:t x/k}} [])")), ["a"]);
    assert!(named(&format!("{ns} (defmacro m [] (g))")).is_empty());
    assert_eq!(
        named("(ns m (:require [d :refer :all])) (defmacro m [] 1)"),
        ["d"]
    );
    assert_eq!(named("(ns m (:use d)) (def v 1)"), ["d"]);
}

#[test]
fn unrequired_and_unnamed_namespaces_are_not_named() {
    let ns = "(ns m (:require [a :as x]))";
    assert!(named(&format!("{ns} (defmacro m [] (other/g) (y/g) :x/k)")).is_empty());
    assert!(named("(defmacro m [] (a/g))").is_empty());
}

#[test]
fn record_keeps_the_ns_form_and_definitions_of_spliced_do_forms() {
    let mut helpers = Helpers::default();
    let forms = read("(ns a) (do (defn f [] 1) (println 2)) (def ^:private g 3) (f)");
    helpers.record("a", &forms);
    let kept: Vec<String> = helpers.sources["a"]
        .iter()
        .map(|f| f.node.to_string())
        .collect();
    assert_eq!(kept.len(), 3);
    assert!(kept[0].starts_with("(ns a"));
    assert!(kept[1].starts_with("(defn f"));
}

#[test]
fn only_embedded_clojure_namespaces_are_owned_by_the_interpreter() {
    for owned in [
        "clojure.core",
        "clojure.string",
        "clojure.java.io",
        "clojure.walk",
        "clojure.zip",
    ] {
        assert!(interpreter_owned(owned), "{owned}");
    }
    for library in [
        "clojure.tools.macro",
        "clojure.tools.reader",
        "cljn.io",
        "lib.support",
        "clojurex.a",
    ] {
        assert!(!interpreter_owned(library), "{library}");
    }
}

#[test]
fn every_used_namespace_that_may_provide_a_name_is_named() {
    let ns = "(ns m (:use [clojure.set :only (union)] [a :only (twice)] b))";
    assert_eq!(
        named(&format!("{ns} (defmacro m [] (twice 1))")),
        ["a", "b"]
    );
    assert_eq!(
        named(&format!("{ns} (defmacro m [] (union 1))")),
        ["b", "clojure.set"]
    );
    assert_eq!(named(&format!("{ns} (defmacro m [] (other 1))")), ["b"]);
}

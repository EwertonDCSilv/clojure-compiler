//! Unit tests for ns_mappings.rs.

use super::*;

fn forms(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

fn first(source: &str) -> SForm {
    forms(source).remove(0)
}

#[test]
fn defn_dash_and_private_metadata_mark_definitions_private() {
    assert!(is_private(&first("(defn- f [] 1)")));
    assert!(is_private(&first("(def ^:private x 1)")));
    assert!(is_private(&first("(defn ^{:private true} f [] 1)")));
    assert!(is_private(&first("(def ^:dynamic ^:private *x* 1)")));
    assert!(!is_private(&first("(defn f [] 1)")));
    assert!(!is_private(&first("(def ^{:private false} x 1)")));
    assert!(!is_private(&first("(def ^:dynamic *x* 1)")));
}

#[test]
fn each_namespace_lists_interns_refers_and_classes() {
    let tables = namespace_tables(
        &forms(
            "(ns a (:require [s :refer [j]] [t :refer :all]) (:use u) (:import (java.util Date)))
         (defrecord P [x]) (defn f [] 1) (defn- g [] 2) (def x 3)
         (ns b) (def y 4)",
        ),
        &BTreeSet::new(),
    );
    let a = tables["a"].source();
    assert!(
        a.contains(":interns {(quote f) (var a/f) (quote g) (var a/g) (quote x) (var a/x)}"),
        "{a}"
    );
    assert!(a.contains(":private #{(quote g)}"), "{a}");
    assert!(a.contains(":refers {(quote j) (quote s/j)}"), "{a}");
    assert!(a.contains(":refer-all [(quote t) (quote u)]"), "{a}");
    assert!(
        a.contains(":classes {(quote Date) (quote java.util.Date) (quote P) :P}"),
        "{a}"
    );
    assert_eq!(
        tables["b"].source(),
        "{:interns {(quote y) (var b/y)} :private #{} :refers {} :refer-all [] :classes {} \
         :exclude #{}}"
    );
}

/// `:refer-clojure :exclude` and `:rename` names are left out of wholesale
/// refers, and a renamed name refers its original (#1115).
#[test]
fn excludes_and_renames_shape_the_refers() {
    let tables = namespace_tables(
        &forms(
            "(ns a (:refer-clojure :exclude [filter map] :rename {remove core-remove}) \
             (:require [l :refer [s w] :rename {w q}]))",
        ),
        &BTreeSet::new(),
    );
    let a = tables["a"].source();
    assert!(
        a.contains(":refers {(quote core-remove) (quote clojure.core/remove) (quote q) (quote l/w) (quote s) (quote l/s)}"),
        "{a}"
    );
    assert!(
        a.contains(":exclude #{(quote clojure.core/filter) (quote clojure.core/map) (quote clojure.core/remove) (quote l/w)}"),
        "{a}"
    );
}

#[test]
fn definitions_before_any_ns_form_belong_to_user() {
    let tables = namespace_tables(&forms("(defn f [] 1)"), &BTreeSet::new());
    assert!(tables["user"].source().contains("(quote f) (var user/f)"));
}

#[test]
fn the_table_has_java_lang_classes_and_record_classes() {
    let source = table_source(
        &forms("(ns a) (defrecord P [x]) (defrecord Q [y])"),
        &BTreeSet::new(),
    );
    assert!(source.contains(":java-lang {"), "{source}");
    assert!(
        source.contains("(quote String) (quote java.lang.String)"),
        "{source}"
    );
    assert!(!source.contains("(quote java.lang.String) (quote java.lang.String)"));
    assert!(
        source.contains("(defn __cljn-record-classes [] #{:P :Q})"),
        "{source}"
    );
}

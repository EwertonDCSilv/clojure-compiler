//! Unit tests for `:refer`/`:use` collection.

use super::*;
use clojure_reader::read_all;

fn refers_of(source: &str) -> NamespaceRefers {
    form_refers(&read_all(0, source).expect(source).remove(0))
}

#[test]
fn require_refer_lists_names_and_refer_all_whole_namespaces() {
    let refers =
        refers_of("(ns a (:require [b :as bb :refer [x y]] [c :refer :all] d [e :as ee]))");
    assert_eq!(refers.names.get("x").map(String::as_str), Some("b"));
    assert_eq!(refers.names.get("y").map(String::as_str), Some("b"));
    assert_eq!(refers.all, vec!["c".to_string()]);
    assert_eq!(refers.names.len(), 2);
}

#[test]
fn use_refers_everything_unless_only_lists_names() {
    let refers = refers_of("(ns a (:use f [g] [h :only [z]]))");
    assert_eq!(refers.all, vec!["f".to_string(), "g".to_string()]);
    assert_eq!(refers.names.get("z").map(String::as_str), Some("h"));
}

#[test]
fn other_forms_and_clauses_refer_nothing() {
    assert_eq!(refers_of("(defn f [] 1)"), NamespaceRefers::default());
    assert_eq!(
        refers_of("(ns a (:import (java.io File)) (:refer-clojure :exclude [map]))"),
        NamespaceRefers::default()
    );
}

//! Dependency discovery from `ns` declarations.

use super::{called_requires, declared_requires, parse_requires};

fn requires(text: &str) -> Vec<String> {
    parse_requires(&clojure_reader::read_all(0, text).unwrap())
}

#[test]
fn requires_and_uses_load_in_declaration_order() {
    assert_eq!(
        requires("(ns app (:require [b.core :as b] c (d :as dd)) (:use [e :only (x)] f))"),
        ["b.core", "c", "e", "f"]
    );
}

#[test]
fn as_alias_specs_and_other_forms_load_nothing() {
    assert_eq!(
        requires(
            "(ns app (:require [k :as-alias kk] [l :as ll :as-alias lk] [m :refer [x]])) \
             (other (:require o))"
        ),
        ["m"]
    );
    assert!(requires("(ns app (:import (java.util Date)))").is_empty());
}

#[test]
fn top_level_require_calls_load_their_literal_libspecs() {
    // A `require` outside `ns`, also in a top-level `when`, loads (#1311).
    assert_eq!(
        requires("(ns app) (require '[b.core :as b]) (when x (require 'c '[d :as-alias dd]))"),
        ["b.core", "c"]
    );
    assert!(requires("(ns app) (defn f [] (require 'late))").is_empty());
}

#[test]
fn ns_requires_load_first_and_top_level_requires_at_their_form() {
    // `load_namespace` loads the `ns` requires before the forms, and each
    // top-level require where it stands (#1346).
    let forms = clojure_reader::read_all(0, "(ns app (:require a)) (def x 1) (require 'b)")
        .expect("reader");
    assert_eq!(declared_requires(&forms), ["a"]);
    let called: Vec<_> = forms.iter().map(called_requires).collect();
    assert_eq!(called, [vec![], vec![], vec!["b".to_string()]]);
}

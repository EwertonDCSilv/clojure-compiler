//! Unit tests for caller_classes.rs.

use super::*;

/// The classes each top-level form of `source` declares, in order.
fn classes(source: &str) -> Vec<CallerClass> {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .iter()
        .flat_map(declared_classes)
        .collect()
}

#[test]
fn records_types_and_imports_are_declared_in_order() {
    let source = "(ns app (:require [lib.a :as a]) (:import (java.util UUID Date) java.io.File))
                  (defrecord Oops [why]) (deftype Box [b])";
    assert_eq!(
        classes(source),
        [
            CallerClass::Import("java.util.UUID".into()),
            CallerClass::Import("java.util.Date".into()),
            CallerClass::Import("java.io.File".into()),
            CallerClass::Type("Oops".into()),
            CallerClass::Type("Box".into()),
        ]
    );
}

#[test]
fn other_forms_declare_no_class() {
    assert!(classes("(defn f [] 1) (ns) (defrecord) (println 'Rec) [defrecord R]").is_empty());
}

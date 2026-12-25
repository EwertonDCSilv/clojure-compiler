//! Unit tests for lifting `:test` metadata out of definitions (#1093).

use super::*;

fn read(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

fn lifted(source: &str) -> Option<String> {
    lift(&read(source), "demo").map(|form| form.node.to_string())
}

#[test]
fn defn_with_test_metadata_registers_its_test_after_the_definition() {
    assert_eq!(
        lifted("(defn ^{:test (fn [] 1)} prop [] :ok)").as_deref(),
        Some(
            "(do (defn prop [] :ok) (clojure.core/__cljn-register-var-test! \
             {:ns (quote demo), :name (quote prop), :var (var prop), :test (fn [] 1)}))"
        )
    );
}

#[test]
fn other_metadata_of_the_name_is_kept() {
    let form = lifted("(def ^{:doc \"d\" :test t} answer 42)").expect("lifted");
    assert!(
        form.starts_with("(do (def ^{:doc \"d\"} answer 42) "),
        "{form}"
    );
    let nested = lifted("(clojure.core/defn- ^:private ^{:test t} f [] 1)").expect("lifted");
    assert!(
        nested.starts_with("(do (clojure.core/defn- ^{:private true} f [] 1) "),
        "{nested}"
    );
}

#[test]
fn definitions_without_test_metadata_and_other_forms_are_not_lifted() {
    assert_eq!(lifted("(defn ^{:doc \"d\"} f [] 1)"), None);
    assert_eq!(lifted("(defn f [] 1)"), None);
    assert_eq!(lifted("(defmulti ^{:test t} m identity)"), None);
    assert_eq!(lifted("(foo ^{:test t} f)"), None);
    assert_eq!(lifted("(def ^{:ns/test t} f 1)"), None);
}

#[test]
fn lift_all_rewrites_only_test_definitions() {
    let forms = vec![read("(def a 1)"), read("(def ^{:test t} b 2)")];
    let out: Vec<String> = lift_all(forms, "demo")
        .iter()
        .map(|form| form.node.to_string())
        .collect();
    assert_eq!(out[0], "(def a 1)");
    assert!(out[1].starts_with("(do (def b 2) "), "{}", out[1]);
}

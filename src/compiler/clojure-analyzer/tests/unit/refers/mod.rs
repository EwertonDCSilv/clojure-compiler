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
    let imports_only = refers_of("(ns a (:import (java.io File)) (:refer-clojure :exclude [map]))");
    assert!(imports_only.names.is_empty() && imports_only.all.is_empty());
}

#[test]
fn import_specs_map_short_class_names_to_full_names() {
    let refers = refers_of(
        "(ns a (:import java.util.concurrent.atomic.AtomicLong (clojure.lang ExceptionInfo Named) \
         [java.io File]) (:require [b :refer [x]]))",
    );
    let full = |short: &str| refers.imports.get(short).map(String::as_str);
    assert_eq!(
        full("AtomicLong"),
        Some("java.util.concurrent.atomic.AtomicLong")
    );
    assert_eq!(full("ExceptionInfo"), Some("clojure.lang.ExceptionInfo"));
    assert_eq!(full("Named"), Some("clojure.lang.Named"));
    assert_eq!(full("File"), Some("java.io.File"));
    assert_eq!(refers.imports.len(), 4);
    assert_eq!(refers.names.get("x").map(String::as_str), Some("b"));
    assert!(refers_of("(ns a (:import))").imports.is_empty());
}

#[test]
fn rename_maps_new_names_and_hides_the_original() {
    let refers = refers_of(
        "(ns a (:require [clojure.core :refer [inc dec] :rename {dec minus-one}] \
         [b :refer [x] :rename {x y, 1 z}]))",
    );
    assert_eq!(
        refers.renames.get("minus-one"),
        Some(&("clojure.core".to_string(), "dec".to_string()))
    );
    assert_eq!(
        refers.renames.get("y"),
        Some(&("b".to_string(), "x".to_string()))
    );
    assert_eq!(refers.renames.len(), 2);
    assert!(refers.names.contains_key("inc") && !refers.names.contains_key("dec"));
}

#[test]
fn refer_clojure_rename_maps_new_names_to_clojure_core() {
    let refers = refers_of("(ns a (:refer-clojure :only (inc println) :rename {inc plus-one}))");
    assert_eq!(
        refers.renames.get("plus-one"),
        Some(&("clojure.core".to_string(), "inc".to_string()))
    );
    assert!(refers.names.is_empty() && refers.all.is_empty());
    let excluded = refers_of("(ns a (:refer-clojure :exclude (update)))");
    assert!(excluded.renames.is_empty());
}

/// `(:refer-clojure :exclude [...])` names are recorded for the mapping
/// tables (#1115), in a vector or a list; other options record none.
#[test]
fn refer_clojure_excludes_are_recorded() {
    let refers = refers_of("(ns a (:refer-clojure :exclude [filter map] :rename {remove r}))");
    assert_eq!(refers.core_excludes, ["filter", "map"]);
    assert!(refers.renames.contains_key("r"));
    let listed = refers_of("(ns a (:refer-clojure :exclude (into)))");
    assert_eq!(listed.core_excludes, ["into"]);
    assert!(refers_of("(ns a (:refer-clojure :only [map]))")
        .core_excludes
        .is_empty());
}

#[test]
fn refer_clojure_exclusions_and_renames_build_the_core_mappings() {
    let refers = refers_of(
        "(ns a (:refer-clojure :exclude [when] :rename {cond c}) (:require [b :rename {x y}]))",
    );
    assert!(refers.core_env.shadows_core("when"));
    assert!(refers.core_env.shadows_core("cond"));
    assert_eq!(refers.core_env.renamed_core("c"), Some("cond"));
    assert_eq!(refers.core_env.renamed_core("y"), None);
    assert!(!refers.core_env.shadows_core("x"));
}

/// The diagnostics of analyzing `source`, as `code message` lines.
fn codes(source: &str) -> Vec<String> {
    let forms = read_all(0, source).expect("reader");
    match crate::analyze(&forms) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics
            .items
            .iter()
            .map(|d| format!("{} {}", d.code, d.message))
            .collect(),
    }
}

#[test]
fn a_local_or_an_exclusion_turns_a_recognized_core_name_into_a_call() {
    assert_eq!(
        codes("(let [satisfies? (fn [& a] a)] (satisfies? 1 2))"),
        Vec::<String>::new()
    );
    assert_eq!(
        codes("(ns a (:refer-clojure :exclude [satisfies?])) (defn satisfies? [p x] x) (satisfies? 1 2)"),
        Vec::<String>::new()
    );
    let core = codes("(satisfies? 1 2)");
    assert!(core[0].starts_with("E0100"), "{core:?}");
}

#[test]
fn a_top_level_require_adds_its_referred_names() {
    // `(require '[lib :refer [x]])` outside `ns` refers `x` (#1311).
    let mut refers = refers_of("(ns a (:require [b :refer [x]]))");
    let call = read_all(0, "(when ok (require '[c :refer [y] :rename {y z}] 'd))")
        .expect("reader")
        .remove(0);
    refers.add_top_level_requires(&call);
    assert_eq!(refers.names.get("x").map(String::as_str), Some("b"));
    assert_eq!(
        refers.renames.get("z"),
        Some(&("c".to_string(), "y".to_string()))
    );
    let mut computed = NamespaceRefers::default();
    let late = read_all(0, "(defn f [] (require '[e :refer [w]]))")
        .expect("reader")
        .remove(0);
    computed.add_top_level_requires(&late);
    assert!(computed.names.is_empty());
}

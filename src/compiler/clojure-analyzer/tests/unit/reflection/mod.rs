//! Unit tests for reflection.rs.

use super::*;
use crate::JdkEmulation;
use std::collections::HashMap;

fn forms(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

fn table_source_of(forms: &[SForm]) -> String {
    table_source(forms, &BTreeSet::new())
}

fn tables(source: &str) -> Vec<SForm> {
    let deftypes = HashMap::new();
    let classes = BuildClasses {
        deftypes: &deftypes,
        emulation: JdkEmulation::Enabled,
    };
    table_forms(&forms(source), &classes, &BTreeSet::new())
}

#[test]
fn programs_without_reflection_get_no_table() {
    assert!(tables("(ns a) (defn f [] 1) (f)").is_empty());
}

#[test]
fn the_table_lists_every_namespace_and_top_level_definition() {
    let source = table_source_of(&forms(
        "(ns a.b) (defn f [] 1) (def x 2) (ns c) (defn- g [] (resolve 'a.b/f))",
    ));
    assert!(source.contains("(quote a.b/f) a.b/f"), "{source}");
    assert!(source.contains("(quote a.b/x) a.b/x"), "{source}");
    assert!(source.contains("(quote c/g) c/g"), "{source}");
    assert!(
        source.contains("#{(quote a.b) (quote c) (quote clojure.core) (quote user)}"),
        "{source}"
    );
    // `(ns clojure.core)`, the var table, the namespaces, the aliases (#901), the
    // namespace mappings and the record classes (#902), the class table (#907)
    // and the constructor table (#933).
    assert_eq!(tables("(ns c) (resolve 'x)").len(), 8);
    assert_eq!(tables("(ns c) (Class/forName \"c.R\")").len(), 8);
    assert_eq!(tables("(ns c) (.getConstructors c)").len(), 8);
}

#[test]
fn the_alias_table_lists_only_require_as_aliases() {
    let source = alias_table_source(&forms(
        "(ns a (:require [x.y :as y] [z.w] p.q)) (ns b) (ns-aliases 'a)",
    ));
    assert_eq!(source, "{(quote a) {(quote y) (quote x.y)} (quote b) {}}");
}

#[test]
fn the_alias_table_adds_top_level_alias_calls_to_the_namespace_they_follow() {
    let source = alias_table_source(&forms(
        "(alias 'u 'u.ns) (ns a) (try (alias 's 'clojure.string) (catch Exception _)) \
         (alias x 'not.quoted) (ns b) (do (alias 'w 'clojure.walk))",
    ));
    assert_eq!(
        source,
        "{(quote a) {(quote s) (quote clojure.string)} (quote b) {(quote w) (quote clojure.walk)} \
         (quote user) {(quote u) (quote u.ns)}}"
    );
}

#[test]
fn substitute_replaces_only_the_placeholder() {
    let template = forms("(let [s __cljn_arg] (g __cljn_arg other))").remove(0);
    let arg = forms("(quote s)").remove(0);
    assert_eq!(
        substitute(template, &arg).node.to_string(),
        "(let [s (quote s)] (g (quote s) other))"
    );
}

#[test]
fn unmapped_definitions_leave_the_var_table() {
    let unmapped = BTreeSet::from(["a/f".to_string()]);
    let source = table_source(&forms("(ns a) (defn f [] 1) (def x 2)"), &unmapped);
    assert!(!source.contains("(quote a/f) a/f"), "{source}");
    assert!(!source.contains("(var a/f)"), "{source}");
    assert!(source.contains("(quote a/x) a/x"), "{source}");
}

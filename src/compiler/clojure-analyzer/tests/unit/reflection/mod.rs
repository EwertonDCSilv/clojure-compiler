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
    // The definitions are Vars of the mapping table, which `resolve` reads
    // (#1115); no separate table of values is generated.
    assert!(source.contains("(quote f) (var a.b/f)"), "{source}");
    assert!(source.contains("(quote x) (var a.b/x)"), "{source}");
    assert!(source.contains("(quote g) (var c/g)"), "{source}");
    assert!(!source.contains("__cljn-var-table"), "{source}");
    assert!(
        source.contains("#{(quote a.b) (quote c) (quote clojure.core) (quote user)}"),
        "{source}"
    );
    // `(ns clojure.core)`, the namespaces, the aliases (#901), the namespace
    // mappings and the record classes (#902), the class table (#907) and the
    // constructor table (#933).
    assert_eq!(tables("(ns c) (resolve 'x)").len(), 7);
    assert_eq!(tables("(ns c) (Class/forName \"c.R\")").len(), 7);
    assert_eq!(tables("(ns c) (.getConstructors c)").len(), 7);
}

#[test]
fn resolve_reads_the_namespace_it_is_compiled_in() {
    let span = Span::point(0, 0);
    assert_eq!(current_ns_form("a.b", span).node.to_string(), "(quote a.b)");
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
fn unmapped_definitions_leave_the_mapping_table() {
    let unmapped = BTreeSet::from(["a/f".to_string()]);
    let source = table_source(&forms("(ns a) (defn f [] 1) (def x 2)"), &unmapped);
    assert!(!source.contains("(var a/f)"), "{source}");
    assert!(source.contains("(quote x) (var a/x)"), "{source}");
}

#[test]
fn a_require_call_checks_its_libspecs_against_the_build_namespaces() {
    let args = forms("(symbol s) (quote [a.b :as b]) :reload");
    let span = args[0].span;
    assert_eq!(
        require_call(&args, span).node.to_string(),
        "(clojure.core/__cljn-require [(symbol s) (quote [a.b :as b]) :reload] \
         (clojure.core/__cljn-namespaces))"
    );
    assert_eq!(
        require_call(&[], span).node.to_string(),
        "(clojure.core/__cljn-require [] (clojure.core/__cljn-namespaces))"
    );
}

#[test]
fn a_require_call_gets_the_namespace_table() {
    assert!(!tables("(ns a) (defn f [s] (require s))").is_empty());
}

#[test]
fn a_resolve_with_an_environment_skips_its_symbols() {
    let [env, sym] = <[SForm; 2]>::try_from(forms("{} 'inc")).expect("two forms");
    let span = env.span;
    let form = with_env(&env, &sym, |s| core_call("resolve", vec![s], span), span);
    assert_eq!(
        form.node.to_string(),
        "(let* [__cljn_resolve_env {} __cljn_resolve_sym (quote inc)] \
         (if (clojure.core/contains? __cljn_resolve_env __cljn_resolve_sym) nil \
         (clojure.core/resolve __cljn_resolve_sym)))"
    );
}

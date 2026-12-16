//! Unit tests for main.rs.

use super::project::{implicit_builtin_requires, is_preloaded, user_namespace_form};

fn read(source: &str) -> Vec<clojure_syntax::SForm> {
    clojure_reader::read_all(0, source).expect("test source should parse")
}

#[test]
fn implicit_builtin_requires_walk_nested_forms_once_in_source_order() {
    let forms = read(
        "(ns app.core)\n\
             (def calls [(cljn.io/exists? \"x\") \
                         {:env (cljn.process/getenv \"HOME\")}])\n\
             (cljn.io/file? \"x\")",
    );

    assert_eq!(
        implicit_builtin_requires(&forms),
        vec!["cljn.io".to_string(), "cljn.process".to_string()]
    );
}

#[test]
fn implicit_builtin_requires_ignores_unbundled_namespaces() {
    let forms = read("(ns app.core)\n(user.library/call)");

    assert!(implicit_builtin_requires(&forms).is_empty());
}

#[test]
fn an_entry_without_ns_starts_in_user() {
    let forms = read("(defn regex-groups [a] a)\n(prn 1)");
    let form = user_namespace_form(&forms).expect("user ns form");
    assert_eq!(form.node.to_string(), "(ns user)");
    assert_eq!(form.span, clojure_span::Span::point(0, 0));
}

#[test]
fn an_entry_with_ns_or_no_forms_keeps_its_own_namespace() {
    assert!(user_namespace_form(&read("(ns app.core)\n(defn f [] 1)")).is_none());
    assert!(user_namespace_form(&read("^{:doc \"x\"} (ns app.core)")).is_none());
    assert!(user_namespace_form(&[]).is_none());
    let late = user_namespace_form(&read("(def x 1)\n(ns app.core)"));
    assert!(late.is_some(), "forms before a later ns form live in user");
}

#[test]
fn clojure_core_is_preloaded_but_other_namespaces_are_not() {
    assert!(is_preloaded("clojure.core"));
    assert!(!is_preloaded("clojure.string"));
    assert!(!is_preloaded("clojure.core.async"));
    assert!(!is_preloaded("app.core"));
}

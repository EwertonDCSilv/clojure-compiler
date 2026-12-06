//! Unit tests for var_objects.rs.

use super::*;

/// The diagnostics of analyzing program `source` as `code message` lines. The
/// compiled core is not loaded here, so a resolved `var` reports the missing
/// `clojure.core/__cljn-var` instead of a `var` error.
fn diagnostics(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    match crate::analyze(&forms) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics
            .items
            .iter()
            .map(|d| format!("{} {}", d.code, d.message))
            .collect(),
    }
}

/// Whether analyzing `source` reports a `var` diagnostic.
fn var_rejected(source: &str) -> bool {
    diagnostics(source)
        .iter()
        .any(|d| d.starts_with("E0100 var "))
}

#[test]
fn var_form_interns_by_qualified_name_with_a_qualified_getter() {
    let span = Span::point(0, 0);
    let name = Name::qualified("a.b", "x");
    let form = var_form(name.clone(), setter_form(&name, span), span);
    assert_eq!(
        form.node.to_string(),
        "(clojure.core/__cljn-var (quote a.b/x) (fn* [] a.b/x) \
         (fn* [__cljn_var_value] (__cljn-set-global! a.b/x __cljn_var_value)))"
    );
    let function = var_form(name, Spanned::new(Form::Nil, span), span);
    assert!(function.node.to_string().ends_with("(fn* [] a.b/x) nil)"));
}

#[test]
fn with_bindings_expands_to_with_bindings_star_with_a_thunk() {
    let args = clojure_reader::read_all(0, "m (f) (g)").expect("reader");
    let span = Span::point(0, 0);
    assert_eq!(
        expand("with-bindings", &args, span).map(|f| f.node.to_string()),
        Some("(clojure.core/with-bindings* m (fn* [] (f) (g)))".into())
    );
    assert_eq!(expand("with-bindings", &[], span), None);
    assert_eq!(expand("binding", &args, span), None);
}

#[test]
fn var_resolves_own_aliased_and_referred_definitions() {
    assert!(!var_rejected("(def x 1)\n(var x)\n"));
    assert!(!var_rejected("(def x 1)\n(let [x 2] (var x))\n"));
    let aliased = "(ns a.b)\n(def x 1)\n(ns c.d (:require [a.b :as ab]))\n(var ab/x)\n";
    assert!(!var_rejected(aliased));
    let referred = "(ns a.b)\n(def x 1)\n(ns c.d (:require [a.b :refer [x]]))\n(var x)\n";
    assert!(!var_rejected(referred));
}

#[test]
fn var_rejects_locals_literals_and_wrong_arity() {
    let local = diagnostics("(defn f [y] (var y))\n");
    assert!(
        local
            .iter()
            .any(|d| d.starts_with("E0100 var não resolvida: y")),
        "{local:?}"
    );
    assert!(var_rejected("(var 1)\n"));
    assert!(var_rejected("(var)\n"));
    assert!(var_rejected("(def x 1)\n(var x x)\n"));
    assert!(var_rejected("(ns a.b)\n(def x 1)\n(ns c.d)\n(var x)\n"));
}

//! Unit tests for protocol_values.rs.

use super::*;

fn rewritten(source: &str) -> String {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let out = rewrite(&forms);
    out.last().expect("a form").node.to_string()
}

const PROGRAM: &str = "(ns a.b-c) (defprotocol P (m [x])) (defrecord R [] P (m [_] 1)) \
                       (deftype T [] P (m [_] 2)) (defrecord S []) \
                       (extend-type S P (m [_] 3)) (extend-type String P (m [_] 4)) \
                       (extend-type nil P (m [_] 5)) (extend-type x.Y P (m [_] 6))";

#[test]
fn interface_tests_check_the_inline_implementors() {
    assert_eq!(
        rewritten(&format!("{PROGRAM} (instance? a.b_c.P v)")),
        "(clojure.core/contains? (quote #{:R a.b_c.T}) (clojure.core/type v))"
    );
}

#[test]
fn other_instance_tests_and_quoted_forms_are_kept() {
    assert_eq!(
        rewritten(&format!("{PROGRAM} (instance? P v)")),
        "(instance? P v)"
    );
    assert_eq!(
        rewritten(&format!("{PROGRAM} (instance? String v)")),
        "(instance? String v)"
    );
    assert_eq!(
        rewritten(&format!("{PROGRAM} (quote (instance? a.b_c.P v))")),
        "(quote (instance? a.b_c.P v))"
    );
}

#[test]
fn impls_map_each_extended_class_to_method_functions() {
    let out = rewritten(&format!("{PROGRAM} (defn f [] [(:impls P) (:impls Z)])"));
    let fun = "{:m (fn [& args] (clojure.core/apply a.b-c/m args))}";
    assert!(out.contains(&format!(":S {fun}")), "{out}");
    assert!(
        out.contains(&format!("(quote java.lang.String) {fun}")),
        "{out}"
    );
    assert!(out.contains(&format!("nil {fun}")), "{out}");
    assert!(out.contains(&format!("(quote x.Y) {fun}")), "{out}");
    assert!(
        !out.contains(":R "),
        "inline implementations are not extensions: {out}"
    );
    assert!(out.contains("(:impls Z)"), "{out}");
}

#[test]
fn programs_without_protocols_are_unchanged() {
    assert_eq!(rewritten("(instance? a.P v)"), "(instance? a.P v)");
}

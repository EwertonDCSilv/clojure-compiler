//! Unit tests for forward_declarations.rs.

use super::*;

fn forms(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

fn kept(source: &str) -> Vec<String> {
    resolve(forms(source))
        .iter()
        .map(|form| form.node.to_string())
        .collect()
}

const DECLARED: &str = "^{:declared true}";

#[test]
fn a_declaration_of_an_undefined_name_interns_a_var() {
    let source = format!("(ns a) (def {DECLARED} u) (println u)");
    assert_eq!(kept(&source).len(), 3);
}

#[test]
fn a_declaration_of_a_defined_name_is_dropped() {
    for definition in [
        "(defn f [] 1)",
        "(def f 1)",
        "(defmulti f :k)",
        "(defprotocol P (f [x]))",
        "(defrecord f [])",
    ] {
        let source = format!("(ns a) (def {DECLARED} f) {definition}");
        assert_eq!(kept(&source).len(), 2, "{definition}");
    }
    let constructor = format!("(ns a) (def {DECLARED} ->R) (defrecord R [])");
    assert_eq!(kept(&constructor).len(), 2);
}

#[test]
fn a_definition_in_another_namespace_does_not_count() {
    let source = format!("(ns b) (defn f [] 1) (ns a) (def {DECLARED} f)");
    assert_eq!(kept(&source).len(), 4);
}

#[test]
fn a_core_or_primitive_name_stays_the_core_definition() {
    let core = format!("(ns clojure.core) (defn mapv [f c] c) (ns a) (def {DECLARED} mapv)");
    assert_eq!(kept(&core).len(), 3);
    let primitive = format!("(ns a) (def {DECLARED} inc)");
    assert_eq!(kept(&primitive).len(), 1);
}

#[test]
fn other_forms_are_not_declarations() {
    for source in [
        "(def u)",
        "(def ^{:declared false} u)",
        "(def ^{:declared true} a/u)",
    ] {
        assert_eq!(forward_declaration(&forms(source)[0]), None, "{source}");
    }
    let nested = format!("(def ^:private {DECLARED} u)");
    assert_eq!(forward_declaration(&forms(&nested)[0]), Some("u"));
}

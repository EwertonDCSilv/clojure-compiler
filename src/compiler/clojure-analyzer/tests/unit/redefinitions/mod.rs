//! Unit tests for redefinitions.rs.

use super::*;

/// The text of each form of `source` after [`lower`].
fn lowered(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    lower(&forms).iter().map(|f| f.node.to_string()).collect()
}

#[test]
fn a_redefined_defn_becomes_a_def_of_a_function() {
    let forms = lowered(
        "(ns a) (defn f \"doc\" {:k 1} [x] x) (defn- f ([] 1) ([y] y)) (defn g [] (f))\n\
         (def h 1) (defn h [] 2)",
    );
    assert_eq!(forms[1], "(def f (clojure.core/fn [x] x))");
    assert_eq!(
        forms[2],
        "(def ^:private f (clojure.core/fn ([] 1) ([y] y)))"
    );
    assert_eq!(
        forms[3], "(defn g [] (f))",
        "a name defined once keeps its defn"
    );
    assert_eq!(forms[5], "(def h (clojure.core/fn [] 2))");
}

#[test]
fn namesakes_of_other_namespaces_and_declarations_are_no_redefinitions() {
    let source = "(ns a) (defn f [] 1) (def g) (defn g [] 2) (ns b) (defn f [] 3)";
    let forms = lowered(source);
    assert_eq!(forms[1], "(defn f [] 1)");
    assert_eq!(forms[3], "(defn g [] 2)");
    assert_eq!(forms[5], "(defn f [] 3)");
}

#[test]
fn a_dynamic_defn_becomes_a_def_of_a_function() {
    let forms = lowered(
        "(ns a) (defn ^:dynamic f [x] x) (defn- ^{:dynamic true} g [] 1)\n\
         (defn ^{:dynamic false} h [] 2) (defn ^:private k [] 3)",
    );
    assert_eq!(forms[1], "(def ^{:dynamic true} f (clojure.core/fn [x] x))");
    assert_eq!(
        forms[2],
        "(def ^:private ^{:dynamic true} g (clojure.core/fn [] 1))"
    );
    assert_eq!(forms[3], "(defn ^{:dynamic false} h [] 2)");
    assert_eq!(forms[4], "(defn ^{:private true} k [] 3)");
}

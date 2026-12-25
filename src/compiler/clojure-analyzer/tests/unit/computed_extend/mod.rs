//! Unit tests for computed_extend.rs.

use super::*;

fn form(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

fn items(source: &str) -> Vec<SForm> {
    match form(source).node {
        Form::List(items) => items,
        other => panic!("expected a list, got {other}"),
    }
}

/// The `code message` lines of analyzing program `source`, empty when it
/// analyzes. Stand-ins replace the compiled core's functions.
fn diagnostics(source: &str) -> Vec<String> {
    let program = format!(
        "(ns clojure.core) (defn __cljn-extend-fn [i k p x] (get i k)) \
         (defn reduce [f init coll] init) (defn class [x] x) \
         (ns user) (defprotocol P (m [x]) (n [x y])) {source}"
    );
    let forms = clojure_reader::read_all(0, &program).expect("reader");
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
fn only_calls_are_computed_targets() {
    for (source, computed) in [
        ("nil", false),
        ("1", false),
        ("()", false),
        ("String", false),
        ("java.util.Map", false),
        ("c", false),
        ("(class 1)", true),
        ("(Class/forName \"[D\")", true),
    ] {
        assert_eq!(is_computed(&form(source)), computed, "{source}");
    }
}

#[test]
fn a_computed_extend_type_becomes_extend_with_method_maps() {
    let span = form("x").span;
    let expanded = expand_extend_type(
        &items("((class x) P (m [this] 1) (n ([a] a) ([a b] b)) Q (q [_] 2))"),
        span,
    )
    .expect("a computed target is rewritten");
    assert_eq!(
        expanded.node.to_string(),
        "(clojure.core/extend (class x) P {:m (clojure.core/fn [this] 1), \
         :n (clojure.core/fn ([a] a) ([a b] b))} Q {:q (clojure.core/fn [_] 2)})"
    );
}

#[test]
fn symbol_targets_and_malformed_extend_types_are_left_for_analysis() {
    let span = form("x").span;
    for source in [
        "(String P (m [x] x))",
        "(nil P (m [x] x))",
        "((class x) (m [x] x))",
        "((class x) P (m))",
        "((class x) P :k)",
        "(1 P (m [x] x))",
        "()",
    ] {
        assert!(
            expand_extend_type(&items(source), span).is_none(),
            "{source}"
        );
    }
}

#[test]
fn function_keys_are_dropped_and_other_keys_become_literals() {
    let span = form("x").span;
    assert!(key_form(&Ast::Int(FUNCTION_KEY), span).is_none());
    let printed = |key: Ast| key_form(&key, span).expect("literal").node.to_string();
    assert_eq!(printed(Ast::Int(1006)), "1006");
    assert_eq!(
        printed(Ast::Symbol("java.lang.Class".into())),
        "(quote java.lang.Class)"
    );
    assert_eq!(printed(Ast::Keyword("R".into())), ":R");
    assert!(key_form(&Ast::Nil, span).is_none());
}

#[test]
fn extend_of_a_computed_type_analyzes_inside_functions_too() {
    for source in [
        "(extend (class {}) P {:m (fn [x] 1)})",
        "(extend-type (class 1) P (m [x] x) (n [x y] y))",
        "(extend-protocol P (class []) (m [x] x))",
        "(defn install! [x] (extend (class x) P {:m (fn [x] 2)}))",
    ] {
        assert_eq!(diagnostics(source), Vec::<String>::new(), "{source}");
    }
}

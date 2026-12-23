//! Unit tests for iteration.rs: `for`, `doseq` and `letfn` expansion.

use super::*;

/// The items of the vector `source` reads as.
fn items(source: &str) -> Vec<SForm> {
    let forms = clojure_reader::read_all(0, source).expect("valid source");
    match &forms[0].node {
        Form::Vector(items) => items.clone(),
        other => panic!("expected a vector, got {other:?}"),
    }
}

/// The single form `source` reads as.
fn form(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("valid source")
        .remove(0)
}

#[test]
fn bindings_group_their_following_modifiers() {
    let items = items("[x xs :when (odd? x) :let [y x] y ys :while y]");
    let bindings = parse_bindings("for", &items).unwrap();
    assert_eq!(bindings.len(), 2);
    assert_eq!(
        bindings[0].modifiers,
        vec![Modifier::When(&items[3]), Modifier::Let(&items[5])]
    );
    assert_eq!(bindings[1].pattern, &items[6]);
    assert_eq!(bindings[1].modifiers, vec![Modifier::While(&items[9])]);
}

#[test]
fn an_odd_binding_vector_is_rejected() {
    assert_eq!(
        parse_bindings("doseq", &items("[x]")).unwrap_err(),
        "doseq requer pares de bindings"
    );
}

#[test]
fn a_modifier_needs_a_binding_before_it() {
    assert_eq!(
        parse_bindings("for", &items("[:when true x xs]")).unwrap_err(),
        "for: modificador antes do primeiro binding"
    );
}

#[test]
fn an_unknown_modifier_is_rejected() {
    assert_eq!(
        parse_bindings("for", &items("[x xs :until y]")).unwrap_err(),
        "for: modificador desconhecido :until"
    );
}

#[test]
fn an_empty_binding_vector_is_rejected() {
    assert_eq!(
        parse_bindings("for", &items("[]")).unwrap_err(),
        "for requer ao menos um binding"
    );
}

#[test]
fn a_letfn_spec_names_a_function_with_methods() {
    let spec = form("(f [x] x)");
    let (name, methods) = letfn_spec(&spec).unwrap();
    assert_eq!(name.node.to_string(), "f");
    assert_eq!(methods.len(), 2);
}

#[test]
fn a_letfn_spec_needs_an_unqualified_name_and_a_method() {
    for bad in ["f", "(f)", "(a/f [x] x)", "([x] x)"] {
        assert!(letfn_spec(&form(bad)).is_err(), "{bad}");
    }
}

#[test]
fn a_for_without_a_binding_vector_is_rejected() {
    let span = form("x").span;
    assert_eq!(
        expand("for", &[], span, "t").unwrap_err(),
        "for requer um vetor de bindings"
    );
    assert_eq!(
        expand("for", &[form("x")], span, "t").unwrap_err(),
        "for requer um vetor de bindings"
    );
}

#[test]
fn a_doseq_without_bindings_runs_its_body_once() {
    let span = form("x").span;
    let expanded = expand("doseq", &[form("[]"), form("(f)")], span, "t").unwrap();
    assert_eq!(expanded.node.to_string(), "(do (f))");
}

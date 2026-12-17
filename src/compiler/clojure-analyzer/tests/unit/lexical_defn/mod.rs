//! Structural checks for lifting slots without moving closure initializers.

use super::*;

fn heads(forms: &[SForm]) -> Vec<&str> {
    forms
        .iter()
        .filter_map(|form| {
            let Form::List(items) = form.node.strip_meta() else {
                return None;
            };
            let Form::Symbol(name) = items.first()?.node.strip_meta() else {
                return None;
            };
            Some(name.name.as_str())
        })
        .collect()
}

#[test]
fn declares_slots_and_preserves_statement_order() {
    let forms =
        clojure_reader::read_all(0, "(let [x 1] (defn f [] x) (f) (defn- g [] x))").unwrap();
    let lowered = lower(forms);
    assert_eq!(heads(&lowered), ["def", "def", "let"]);
    let Form::List(body) = &lowered[2].node else {
        panic!("expected lowered let");
    };
    assert_eq!(
        heads(&body[2..]),
        ["__cljn-set-global!", "f", "__cljn-set-global!"]
    );
}

#[test]
fn keeps_invalid_or_deeper_definitions_for_normal_diagnostics() {
    let forms =
        clojure_reader::read_all(0, "(let [] (defn f)) (let [] (if true (defn g [] 1)))").unwrap();
    let lowered = lower(forms);
    assert_eq!(heads(&lowered), ["let", "let"]);
}

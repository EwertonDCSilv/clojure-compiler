//! Unit tests for ns_unmap.rs.

use super::*;

fn forms(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

fn unmapped_after(source: &str) -> Vec<String> {
    apply(&forms(source)).1.into_iter().collect()
}

#[test]
fn a_current_namespace_unmap_becomes_nil_and_is_recorded() {
    let (out, unmapped) = apply(&forms("(ns a) (defn f [] 1) (ns-unmap *ns* 'f) (f)"));
    assert_eq!(out.len(), 4);
    assert!(matches!(out[2].node, Form::Nil));
    assert_eq!(unmapped.into_iter().collect::<Vec<_>>(), ["a/f"]);
}

#[test]
fn the_quoted_current_namespace_and_clojure_core_head_are_accepted() {
    assert_eq!(
        unmapped_after("(ns a.b) (clojure.core/ns-unmap 'a.b '->R) (ns-unmap 'a.b 'x)"),
        ["a.b/->R", "a.b/x"]
    );
}

#[test]
fn a_later_definition_maps_the_name_again() {
    assert!(unmapped_after("(ns a) (ns-unmap *ns* 'f) (def f 2)").is_empty());
    assert_eq!(
        unmapped_after("(ns a) (ns-unmap *ns* 'f) (ns b) (defn f [] 1)"),
        ["a/f"]
    );
}

#[test]
fn other_shapes_are_left_for_the_analyzer() {
    for source in [
        "(ns a) (ns-unmap 'b 'f)",
        "(ns a) (ns-unmap *ns* f)",
        "(ns a) (ns-unmap *ns* 'b/f)",
        "(ns a) (ns-unmap *ns*)",
        "(ns a) (my/ns-unmap *ns* 'f)",
    ] {
        let (out, unmapped) = apply(&forms(source));
        assert!(unmapped.is_empty(), "{source}");
        assert!(!matches!(out[1].node, Form::Nil), "{source}");
    }
}

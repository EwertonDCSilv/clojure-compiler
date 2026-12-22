//! Unit tests for splicing top-level `do` forms.

use super::*;

/// The forms read from `source`, printed one per entry after splicing.
fn spliced(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).unwrap();
    splice_top_level_do(&forms)
        .iter()
        .map(|form| form.node.to_string())
        .collect()
}

/// The forms read from `source`, printed one per entry, without splicing.
fn read(source: &str) -> Vec<String> {
    clojure_reader::read_all(0, source)
        .unwrap()
        .iter()
        .map(|form| form.node.to_string())
        .collect()
}

#[test]
fn top_level_do_forms_become_top_level_forms_in_order() {
    assert_eq!(
        spliced("(do (def a 1) (defn f [] a)) (f)"),
        read("(def a 1) (defn f [] a) (f)")
    );
}

#[test]
fn nested_and_empty_top_level_do_forms_are_spliced() {
    assert_eq!(
        spliced("(do (do (def c 3)) (do) (do (do x) y)) (do)"),
        read("(def c 3) x y")
    );
}

#[test]
fn spliced_forms_keep_their_spans() {
    let forms = clojure_reader::read_all(0, "(do (def a 1))").unwrap();
    let Form::List(items) = &forms[0].node else {
        panic!("expected a list");
    };
    assert_eq!(splice_top_level_do(&forms)[0].span, items[1].span);
}

#[test]
fn non_top_level_and_qualified_do_forms_are_kept() {
    let source = "(let [] (do (def a 1))) (other/do (def b 2)) [do 1] (quote (do x))";
    assert_eq!(spliced(source), read(source));
}

#[test]
fn top_level_do_body_recognizes_only_the_do_special_form() {
    let forms = clojure_reader::read_all(0, "(do 1 2) (do) (dox 1) do").unwrap();
    assert_eq!(top_level_do_body(&forms[0]).map(<[_]>::len), Some(2));
    assert_eq!(top_level_do_body(&forms[1]).map(<[_]>::len), Some(0));
    assert!(top_level_do_body(&forms[2]).is_none());
    assert!(top_level_do_body(&forms[3]).is_none());
}

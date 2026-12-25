//! Unit tests for multimethods.rs.

use super::expand;
use clojure_span::Span;

/// The expansion of the macro call `source`, printed, or `None`.
fn expansion(source: &str) -> Option<String> {
    let forms = clojure_reader::read_all(0, source).expect("read");
    let clojure_syntax::Form::List(items) = &forms[0].node else {
        panic!("list")
    };
    let clojure_syntax::Form::Symbol(name) = &items[0].node else {
        panic!("symbol")
    };
    expand(&name.name, &items[1..], Span::new(0, 0, 0)).map(|form| form.node.to_string())
}

#[test]
fn defmulti_skips_documentation_and_reads_the_default_and_hierarchy_options() {
    assert_eq!(
        expansion("(defmulti f \"doc\" {:a 1} :kind :hierarchy h :default :none)").unwrap(),
        "(def f (__multi-fn \"f\" :kind :none h))"
    );
    assert_eq!(
        expansion("(defmulti f identity)").unwrap(),
        "(def f (__multi-fn \"f\" identity :default nil))"
    );
    assert_eq!(
        expansion("(defmulti f \"only-a-dispatch-string\")").unwrap(),
        "(def f (__multi-fn \"f\" \"only-a-dispatch-string\" :default nil))"
    );
}

#[test]
fn defmethod_wraps_its_tail_in_a_fn() {
    assert_eq!(
        expansion("(defmethod f :x [a] (inc a))").unwrap(),
        "(__add-method f :x (clojure.core/fn [a] (inc a)))"
    );
    assert_eq!(
        expansion("(defmethod f :x ([a] a) ([a b] b))").unwrap(),
        "(__add-method f :x (clojure.core/fn ([a] a) ([a b] b)))"
    );
}

#[test]
fn malformed_forms_and_other_names_do_not_expand() {
    for source in [
        "(defmulti)",
        "(defmulti f)",
        "(defmulti \"f\" identity)",
        "(defmethod f)",
        "(defmethod f :x)",
        "(when-let [a 1] a)",
    ] {
        assert_eq!(expansion(source), None, "{source}");
    }
}

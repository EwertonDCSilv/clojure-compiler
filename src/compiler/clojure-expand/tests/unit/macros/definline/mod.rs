//! Unit tests for definline.rs.

use super::*;

fn forms(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

fn expanded(source: &str) -> Option<String> {
    let call = forms(source).remove(0);
    let Form::List(items) = &call.node else {
        panic!("not a call");
    };
    expand("definline", &items[1..], call.span).map(|form| form.node.to_string())
}

/// The reader here has no namespace, so syntax quote leaves symbols as
/// written.
#[test]
fn a_template_becomes_the_function_body() {
    assert_eq!(
        expanded("(definline twice [x] `(* 2 ~x))").as_deref(),
        Some("(do (clojure.core/defn twice [x] (* 2 x)) (var twice))")
    );
}

#[test]
fn a_docstring_and_nested_collections_are_kept() {
    assert_eq!(
        expanded("(definline g \"doc\" [a b] `(get (meta ~a) [~b :k] {:x ~a} #{1}))").as_deref(),
        Some(
            "(do (clojure.core/defn g \"doc\" [a b] \
             (get (meta a) [b :k] {:x a} #{1})) (var g))"
        )
    );
}

#[test]
fn other_templates_and_shapes_stay_unexpanded() {
    for source in [
        "(definline f [x] (list 'inc x))",
        "(definline f [x] `(inc ~@x))",
        "(definline f [& xs] `(inc ~xs))",
        "(definline f [x])",
        "(definline a/f [x] `~x)",
        "(definline f [x] `(f ~y))",
    ] {
        assert_eq!(expanded(source), None, "{source}");
    }
    assert!(expand("defn", &forms("f [x] x"), forms("x")[0].span).is_none());
}

#[test]
fn an_odd_map_template_is_rejected() {
    assert_eq!(pairs(forms("1 2 3")), None);
    assert_eq!(pairs(forms("1 2")).map(|p| p.len()), Some(1));
}

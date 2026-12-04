//! Unit tests for the pure pattern parsers of `destructure`.

use super::*;
use clojure_reader::read_all;

fn form(source: &str) -> SForm {
    read_all(0, source).expect(source).remove(0)
}

fn vector_items(source: &str) -> Vec<SForm> {
    match form(source).node {
        Form::Vector(items) => items,
        other => panic!("não é vetor: {other:?}"),
    }
}

fn map_entries(source: &str) -> Vec<(SForm, SForm)> {
    match form(source).node {
        Form::Map(entries) => entries,
        other => panic!("não é mapa: {other:?}"),
    }
}

#[test]
fn vector_elements_classify_positions_rest_and_as() {
    let items = vector_items("[a [b] & more :as all]");
    let elements = vector_elements(&items).unwrap();
    assert!(matches!(elements[0], Element::Positional(_)));
    assert!(matches!(elements[1], Element::Positional(_)));
    assert!(matches!(elements[2], Element::Rest(_)));
    assert_eq!(elements[3], Element::As("all".into()));
    assert!(vector_elements(&[]).unwrap().is_empty());
}

#[test]
fn vector_elements_reject_missing_operands_and_bindings_after_rest() {
    for source in ["[a &]", "[a :as]", "[a :as [b]]", "[a & b c]", "[& a & b]"] {
        let error = vector_elements(&vector_items(source)).unwrap_err();
        assert!(
            error.msg.starts_with("destructuring:"),
            "{source}: {}",
            error.msg
        );
    }
}

#[test]
fn map_pattern_collects_named_reads_defaults_and_whole_name() {
    let entries = map_entries("{:keys [a ns/b :c] :strs [s] :syms [t] :or {a 1} :as m x :x}");
    let pattern = map_pattern(&entries).unwrap();
    assert_eq!(pattern.whole.as_deref(), Some("m"));
    assert_eq!(pattern.defaults.len(), 1);
    assert_eq!(pattern.defaults[0].0, "a");
    let keys: Vec<String> = pattern
        .reads
        .iter()
        .map(|read| match &read.key {
            Key::Literal(key) => pr_str(key),
            Key::Form(form) => format!("form {:?}", form.node),
        })
        .collect();
    assert_eq!(keys[..5], [":a", ":ns/b", ":c", "\"s\"", "t"]);
    assert!(keys[5].starts_with("form"));
    assert!(
        matches!(&pattern.reads[1].target.node, Form::Symbol(n) if n.name == "b" && n.ns.is_none())
    );
}

#[test]
fn map_pattern_rejects_malformed_options_and_targets() {
    for source in [
        "{:keys a}",
        "{:or [a 1]}",
        "{:as [m]}",
        "{:foo [a]}",
        "{1 :a}",
        "{:keys [1]}",
    ] {
        let error = map_pattern(&map_entries(source)).unwrap_err();
        assert!(
            error.msg.starts_with("destructuring:"),
            "{source}: {}",
            error.msg
        );
    }
}

#[test]
fn keyword_arguments_coerce_lists_and_keep_other_values() {
    let span = Span::new(0, 0, 0);
    let list = |items: Vec<Value>| Value::List(List::from_vec(items));
    let key = |name: &str| Value::keyword(Name::simple(name));
    let pairs = list(vec![key("a"), Value::Int(1), key("a"), Value::Int(2)]);
    assert_eq!(pr_str(&keyword_arguments(pairs, span).unwrap()), "{:a 2}");
    assert_eq!(
        pr_str(&keyword_arguments(list(vec![]), span).unwrap()),
        "{}"
    );
    let single = list(vec![Value::Nil]);
    assert_eq!(pr_str(&keyword_arguments(single, span).unwrap()), "nil");
    assert_eq!(
        pr_str(&keyword_arguments(Value::Int(3), span).unwrap()),
        "3"
    );
    let odd = list(vec![key("a"), Value::Int(1), key("b")]);
    assert!(keyword_arguments(odd, span).unwrap_err().msg.contains(":b"));
}

#[test]
fn parameter_patterns_wrap_only_when_a_pattern_was_seen() {
    let span = Span::new(0, 0, 0);
    let body = vec![form("(+ a b)")];
    let mut simple = ParameterPatterns::default();
    assert_eq!(simple.name(&form("a")), "a");
    assert_eq!(simple.wrap(&body, span).len(), 1);
    let mut patterns = ParameterPatterns::default();
    assert_eq!(patterns.name(&form("[a b]")), "destructure 0");
    assert_eq!(patterns.name(&form("{:keys [c]}")), "destructure 1");
    let wrapped = patterns.wrap(&body, span);
    let Form::List(items) = &wrapped[0].node else {
        panic!("esperava let*");
    };
    assert!(matches!(&items[0].node, Form::Symbol(n) if n.name == "let*"));
    assert!(matches!(&items[1].node, Form::Vector(b) if b.len() == 4));
}

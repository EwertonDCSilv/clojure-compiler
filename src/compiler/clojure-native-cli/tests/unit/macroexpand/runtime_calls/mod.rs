//! Unit tests for runtime_calls.rs.

use super::*;

fn form(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

fn items(source: &str) -> Vec<SForm> {
    match form(source).node {
        Form::List(items) => items,
        other => panic!("not a list: {other}"),
    }
}

fn call_of(source: &str, scope: &LexicalScope) -> Option<(Steps, String)> {
    let items = items(source);
    runtime_call(&items, scope).map(|(steps, form)| (steps, form.node.to_string()))
}

#[test]
fn a_quoted_call_names_its_steps_and_form() {
    let scope = LexicalScope::default();
    assert_eq!(
        call_of("(macroexpand-1 '(twice x))", &scope),
        Some((Steps::Once, "(twice x)".into()))
    );
    assert_eq!(
        call_of("(clojure.core/macroexpand (quote (twice x)))", &scope),
        Some((Steps::Fully, "(twice x)".into()))
    );
}

#[test]
fn computed_shadowed_and_other_calls_are_kept() {
    let mut scope = LexicalScope::default();
    for source in [
        "(macroexpand-1 form)",
        "(macroexpand-1 '(a) 1)",
        "(other/macroexpand '(twice x))",
        "(macroexpand-all '(twice x))",
        "(macroexpand-1 (other/quote (twice x)))",
    ] {
        assert_eq!(call_of(source, &scope), None, "{source}");
    }
    scope.bind_pattern(&form("macroexpand"));
    assert_eq!(call_of("(macroexpand '(twice x))", &scope), None);
}

#[test]
fn a_call_without_user_steps_is_kept() {
    let span = form("x").span;
    assert!(replacement(Steps::Once, form("(when a b)"), 0, span).is_none());
}

#[test]
fn user_steps_become_a_quote_or_a_core_call() {
    let span = form("x").span;
    let once = replacement(Steps::Once, form("(do a a)"), 1, span).expect("folded");
    assert_eq!(once.node.to_string(), "(quote (do a a))");
    let fully = replacement(Steps::Fully, form("(when a b)"), 2, span).expect("folded");
    assert_eq!(
        fully.node.to_string(),
        "(clojure.core/macroexpand (quote (when a b)))"
    );
}

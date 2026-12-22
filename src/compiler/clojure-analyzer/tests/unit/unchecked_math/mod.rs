//! Unit tests for the namespace-wide `*unchecked-math*` rewrite (#1095).

use super::*;

fn read_in(source: u32, text: &str) -> Vec<SForm> {
    clojure_reader::read_all(source, text).expect("reader")
}

fn read(text: &str) -> SForm {
    read_in(0, text).remove(0)
}

fn args_of(text: &str) -> Vec<SForm> {
    let Form::List(items) = read(text).node else {
        panic!("esperava uma lista");
    };
    items[1..].to_vec()
}

fn rewritten(name: &str, args: &str) -> Option<String> {
    let op = operator_of(name)?;
    let span = read(args).span;
    unchecked_call(op, &args_of(args), span).map(|form| form.node.to_string())
}

#[test]
fn arithmetic_calls_fold_left_into_the_unchecked_family() {
    assert_eq!(
        rewritten("+", "(_ a b c)").as_deref(),
        Some("(clojure.core/unchecked-add (clojure.core/unchecked-add a b) c)")
    );
    assert_eq!(
        rewritten("*", "(_ a b)").as_deref(),
        Some("(clojure.core/unchecked-multiply a b)")
    );
    assert_eq!(
        rewritten("-", "(_ x)").as_deref(),
        Some("(clojure.core/unchecked-negate x)")
    );
    assert_eq!(
        rewritten("-", "(_ a b)").as_deref(),
        Some("(clojure.core/unchecked-subtract a b)")
    );
    assert_eq!(
        rewritten("inc", "(_ x)").as_deref(),
        Some("(clojure.core/unchecked-inc x)")
    );
    assert_eq!(
        rewritten("dec", "(_ x)").as_deref(),
        Some("(clojure.core/unchecked-dec x)")
    );
}

#[test]
fn arities_the_jvm_does_not_inline_and_other_names_stay_checked() {
    assert_eq!(rewritten("+", "(_)"), None);
    assert_eq!(rewritten("+", "(_ x)"), None);
    assert_eq!(rewritten("*", "(_ x)"), None);
    assert_eq!(rewritten("inc", "(_ a b)"), None);
    assert_eq!(operator_of("quot"), None);
    assert_eq!(operator_of("str"), None);
}

#[test]
fn the_directive_turns_the_setting_on_and_off() {
    let mut state = UncheckedMath::default();
    for (text, enabled) in [
        ("(+ 1 2)", false),
        ("(set! *unchecked-math* :warn-on-boxed)", true),
        ("(+ 1 2)", true),
        ("(set! clojure.core/*unchecked-math* false)", false),
        ("(set! *unchecked-math* true)", true),
        ("(set! *unchecked-math* nil)", false),
        ("(set! *warn-on-reflection* true)", false),
    ] {
        state.track(&read(text));
        assert_eq!(state.enabled, enabled, "{text}");
    }
}

#[test]
fn the_setting_ends_with_its_source_file() {
    let mut state = UncheckedMath::default();
    state.track(&read_in(0, "(set! *unchecked-math* true)").remove(0));
    assert!(state.enabled);
    state.track(&read_in(0, "(+ 1 2)").remove(0));
    assert!(state.enabled);
    state.track(&read_in(1, "(+ 3 4)").remove(0));
    assert!(!state.enabled);
}

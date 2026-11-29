//! Unit tests for destructure.rs.

use super::*;

fn form(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

fn items(source: &str) -> Vec<SForm> {
    match form(source).node {
        Form::List(items) | Form::Vector(items) => items,
        other => panic!("expected a sequence form, got {other}"),
    }
}

/// Returns the diagnostic code and the source text the diagnostic points at.
fn located(source: &str, diagnostic: Diagnostic) -> (&'static str, String) {
    let span = diagnostic.span.expect("diagnostic span");
    (
        diagnostic.code,
        source[span.start as usize..span.end as usize].to_owned(),
    )
}

#[test]
fn validate_accepts_the_vector_grammar_with_nesting_and_metadata() {
    for pattern in [
        "a",
        "^long a",
        "[]",
        "[a b c]",
        "[a [b [c]] & [d e] :as all]",
        "[& rest]",
        "[:as whole]",
        "[_ _]",
    ] {
        assert!(validate(&form(pattern)).is_ok(), "pattern: {pattern}");
    }
}

#[test]
fn validate_reports_the_offending_element() {
    for (pattern, code, at) in [
        ("[a &]", "E0110", "&"),
        ("[a & b c]", "E0110", "c"),
        ("[a & & b]", "E0110", "&"),
        ("[a & :as v]", "E0110", ":as"),
        ("[a :as]", "E0110", ":as"),
        ("[a :as 1]", "E0110", "1"),
        ("[a :as x/y]", "E0110", "x/y"),
        ("[a :as v b]", "E0110", "b"),
        ("[a :as v & r]", "E0110", "&"),
        ("[a/b]", "E0110", "a/b"),
        ("&", "E0110", "&"),
        ("[[x 1]]", "E0110", "1"),
        ("\"s\"", "E0110", "\"s\""),
        ("{:keys [a]}", "E0100", "{:keys [a]}"),
        ("[a & {:keys [b]}]", "E0100", "{:keys [b]}"),
    ] {
        let error = validate(&form(pattern)).expect_err(pattern);
        assert_eq!(
            located(pattern, error),
            (code, at.to_owned()),
            "pattern: {pattern}"
        );
    }
}

#[test]
fn binding_error_distinguishes_invalid_patterns_from_let_star() {
    let invalid = "[a &]";
    assert_eq!(
        located(invalid, binding_error("let*", &form(invalid))),
        ("E0110", "&".to_owned())
    );
    let valid = "[a b]";
    let error = binding_error("loop*", &form(valid));
    assert!(
        error.message.contains("loop* não faz destructuring"),
        "{}",
        error.message
    );
    assert_eq!(located(valid, error), ("E0110", "[a b]".to_owned()));
}

#[test]
fn definition_and_fn_errors_prefer_parameter_diagnostics() {
    let source = "(defn f \"doc\" ([a] a) ([a :as b] b))";
    let args = &items(source)[1..];
    let span = form(source).span;
    assert_eq!(
        located(source, definition_error(args, span)),
        ("E0110", ":as".to_owned())
    );

    let misplaced = "(defn f [a] a)";
    let error = definition_error(&items(misplaced)[1..], form(misplaced).span);
    assert_eq!(
        (error.code, error.message.as_str()),
        ("E0100", "def/defn só é permitido no nível de topo")
    );

    for (simple, at) in [
        ("(fn [a & b c] a)", "c"),
        ("(fn [a & &] a)", "&"),
        ("(fn [a &] a)", "&"),
    ] {
        let error = fn_form_error(&items(simple)[1..], form(simple).span);
        assert_eq!(located(simple, error), ("E0110", at.to_owned()), "{simple}");
    }

    let invalid_fn = "(fn [[a] & b c] a)";
    let error = fn_form_error(&items(invalid_fn)[1..], form(invalid_fn).span);
    assert_eq!(located(invalid_fn, error), ("E0110", "c".to_owned()));

    let unparsable = "(fn 1)";
    let error = fn_form_error(&items(unparsable)[1..], form(unparsable).span);
    assert!(
        error.message.starts_with("fn: forma inválida"),
        "{}",
        error.message
    );
}

#[test]
fn expansions_without_patterns_or_with_malformed_bindings_return_none() {
    let mut gensym = |prefix: &str| format!("g_{prefix}");
    let span = form("x").span;
    for source in ["([a 1] a)", "([[a] 1 b] a)", "(a)", "()"] {
        let args = items(source);
        assert!(
            expand_let(&args, span, &mut gensym).unwrap().is_none(),
            "{source}"
        );
        assert!(
            expand_loop(&args, span, &mut gensym).unwrap().is_none(),
            "{source}"
        );
    }
    for source in ["(f [a & xs] a)", "(f ([a] a) ([a b] b))", "(f)", "(f (a))"] {
        let args = items(source);
        assert!(
            expand_fn("fn", &args, span, &mut gensym).unwrap().is_none(),
            "{source}"
        );
    }
}

#[test]
fn expansions_propagate_the_first_pattern_error() {
    let mut gensym = |prefix: &str| format!("g_{prefix}");
    let span = form("x").span;
    let let_args = items("([[a] v [b &] w] a)");
    assert_eq!(
        expand_let(&let_args, span, &mut gensym).unwrap_err().code,
        "E0110"
    );
    let loop_args = items("([{:a b} v] 1)");
    assert_eq!(
        expand_loop(&loop_args, span, &mut gensym).unwrap_err().code,
        "E0100"
    );
    let fn_args = items("(f [[a] :as b] a)");
    assert_eq!(
        expand_fn("defn", &fn_args, span, &mut gensym)
            .unwrap_err()
            .code,
        "E0110"
    );
}

#[test]
fn rest_after_skipped_items_uses_a_bound_sequence_local() {
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    let args = items("([[a b & r] v] r)");
    let expanded = expand_let(&args, form("x").span, &mut gensym)
        .unwrap()
        .unwrap();
    assert_eq!(
        expanded.node.to_string(),
        "(let* [vec1 v a (nth vec1 0 nil) b (nth vec1 1 nil) seq2 (rest (rest vec1)) \
         r (if (empty? seq2) nil seq2)] r)"
    );
}

#[test]
fn generated_bindings_keep_the_spans_of_their_source_elements() {
    let source = "(let [[a b] v] a)";
    let args = &items(source)[1..];
    let mut gensym = |prefix: &str| format!("g_{prefix}");
    let expanded = expand_let(args, form(source).span, &mut gensym)
        .unwrap()
        .unwrap();
    let Form::List(parts) = &expanded.node else {
        panic!("expected let*");
    };
    let Form::Vector(pairs) = &parts[1].node else {
        panic!("expected bindings");
    };
    let text = |form: &SForm| &source[form.span.start as usize..form.span.end as usize];
    assert_eq!(text(&parts[1]), "[[a b] v]");
    assert_eq!(text(&pairs[0]), "[a b]");
    assert_eq!(text(&pairs[2]), "a");
    assert_eq!(text(&pairs[3]), "a");
    assert_eq!(text(&pairs[5]), "b");
}

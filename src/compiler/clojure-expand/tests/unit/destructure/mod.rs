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

/// Builds the map pattern `source` without the reader's duplicate-key check.
///
/// The reader rejects a map literal that repeats a key (E0031, as in Clojure
/// 1.12.5), so only a form that did not come from the reader can repeat a
/// directive. Reading the entries between brackets keeps every span at its
/// offset in `source`.
fn map_with_repeated_keys(source: &str) -> SForm {
    let entries = &source[1..source.len() - 1];
    let mut pattern = form(&format!("[{entries}]"));
    let mut items = match pattern.node {
        Form::Vector(items) => items.into_iter(),
        other => panic!("expected a vector form, got {other}"),
    };
    let mut pairs = Vec::new();
    while let (Some(key), Some(value)) = (items.next(), items.next()) {
        pairs.push((key, value));
    }
    pattern.node = Form::Map(pairs);
    pattern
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
        "{}",
        "{:keys [a x/b :c] :x/keys [d] :strs [e] :or {a 1 zz 2} :as m}",
        "{a :a [b c] :pt {:keys [d]} :n}",
        "[{:keys [a]} & [{b :b}]]",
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
        ("{:keys a}", "E0110", "a"),
        ("{:keys [1]}", "E0110", "1"),
        ("{:strs [a/b]}", "E0110", "a/b"),
        ("{:as 1}", "E0110", "1"),
        ("{:or [a 1]}", "E0110", "[a 1]"),
        ("{:or {1 2}}", "E0110", "1"),
        ("{1 :a}", "E0110", "1"),
        ("{:foo [a]}", "E0110", ":foo"),
        ("{[x 1] :k}", "E0110", "1"),
        ("{:syms [1]}", "E0110", "1"),
        ("{:syms [:a]}", "E0110", ":a"),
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
fn validate_reports_a_repeated_map_directive() {
    for (pattern, at) in [("{:as m :as n}", ":as"), ("{:or {a 1} :or {b 2}}", ":or")] {
        let read = clojure_reader::read_all(0, pattern).expect_err(pattern);
        assert_eq!(read.items[0].code, "E0031", "pattern: {pattern}");
        let error = validate(&map_with_repeated_keys(pattern)).expect_err(pattern);
        assert_eq!(
            located(pattern, error),
            ("E0110", at.to_owned()),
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
fn a_destructured_parameter_vector_keeps_its_return_tag() {
    // The primitive-hint rewrite reads the tag after destructuring (#1530).
    let mut gensym = |prefix: &str| format!("g_{prefix}");
    let span = form("x").span;
    let expanded = expand_fn("fn", &items("(^long [[a] b] a)"), span, &mut gensym)
        .unwrap()
        .expect("a pattern parameter is rewritten");
    assert!(
        expanded
            .node
            .to_string()
            .starts_with("(clojure.core/fn ^long [g_p__ b] "),
        "{}",
        expanded.node
    );
}

#[test]
fn a_destructured_fn_keeps_its_head_qualified_through_clojure_core() {
    // A namespace that excludes `fn` from clojure.core, as schema.core does,
    // still writes `(clojure.core/fn [[a b]] ...)` (#1349).
    let mut gensym = |prefix: &str| format!("g_{prefix}");
    let span = form("x").span;
    let args = items("([[a b]] a)");
    let expanded = expand_fn("fn", &args, span, &mut gensym)
        .unwrap()
        .expect("a pattern parameter is rewritten");
    let Form::List(parts) = &expanded.node else {
        panic!("list")
    };
    assert_eq!(
        parts[0].node,
        Form::Symbol(clojure_syntax::Name::qualified("clojure.core", "fn"))
    );
}

#[test]
fn defmethod_patterns_move_into_an_inner_let_keeping_name_and_dispatch_value() {
    let mut gensym = |prefix: &str| format!("g_{prefix}");
    let span = form("x").span;
    let expanded = expand_defmethod(&items("(node :text [[_ & text]] text)"), span, &mut gensym)
        .unwrap()
        .expect("a pattern parameter is rewritten");
    let printed = expanded.node.to_string();
    assert!(
        printed == "(clojure.core/defmethod node :text [g_p__] (clojure.core/let [[_ & text] g_p__] text))",
        "{printed}"
    );
    for simple in [
        "(node :rest [& more] more)",
        "(node :a ([v] v) ([v w] w))",
        "(node :k)",
    ] {
        let unchanged = expand_defmethod(&items(simple), span, &mut gensym).unwrap();
        assert!(unchanged.is_none(), "{simple}");
    }
    let invalid = expand_defmethod(&items("(node :k [[x 1]] x)"), span, &mut gensym);
    assert_eq!(invalid.unwrap_err().code, "E0110");
}

#[test]
fn inline_method_patterns_move_into_an_inner_let_after_the_form_prefix() {
    let mut gensym = |prefix: &str| format!("g_{prefix}");
    let span = form("x").span;
    let cases = [
        (
            "defrecord",
            "(R [k] P (m [this {:keys [a]}] a) (n [_ x] x))",
            "(defrecord R [k] P (m [this g_p__] (clojure.core/let [{:keys [a]} g_p__] a)) (n [_ x] x))",
        ),
        (
            "extend-type",
            "(String P (m ([s [a]] a) ([s x y] y)))",
            "(extend-type String P (m ([s g_p__] (clojure.core/let [[a] g_p__] a)) ([s x y] y)))",
        ),
        (
            "reify",
            "(P (m [_ [x]] x))",
            "(reify P (m [_ g_p__] (clojure.core/let [[x] g_p__] x)))",
        ),
    ];
    for (head, args, expected) in cases {
        let expanded = expand_inline_methods(head, &items(args), span, &mut gensym)
            .unwrap()
            .expect("a pattern parameter is rewritten");
        assert_eq!(expanded.node.to_string(), expected);
    }
    for (head, args) in [
        ("deftype", "(T [k] P (m [_ x] x))"),
        ("defmethod", "(m :k [[a]] a)"),
    ] {
        let unchanged = expand_inline_methods(head, &items(args), span, &mut gensym).unwrap();
        assert!(unchanged.is_none(), "{head}");
    }
    let invalid = expand_inline_methods(
        "deftype",
        &items("(T [k] P (m [_ [x 1]] x))"),
        span,
        &mut gensym,
    );
    assert_eq!(invalid.unwrap_err().code, "E0110");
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
    let loop_args = items("([{:keys [1]} v] 1)");
    assert_eq!(
        expand_loop(&loop_args, span, &mut gensym).unwrap_err().code,
        "E0110"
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
        "(let* [vec__1 v a (clojure.core/nth vec__1 0 nil) b (clojure.core/nth vec__1 1 nil) seq__2 (clojure.core/rest (clojure.core/rest vec__1)) \
         r (if (clojure.core/empty? seq__2) nil seq__2)] r)"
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

#[test]
fn map_patterns_read_with_get_and_attach_or_defaults_to_symbol_targets() {
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    let args = items(
        "([{:keys [a x/b :c] :x/keys [d] :strs [e] {f :g} :h :or {a 1 e \"none\" f 3} :as m} v] a)",
    );
    let expanded = expand_let(&args, form("x").span, &mut gensym)
        .unwrap()
        .unwrap();
    let coerce = |raw: &str| {
        format!(
            "(if (clojure.core/seq? {raw}) (if (clojure.core/next {raw}) (clojure.core/apply \
             clojure.core/array-map {raw}) (if (clojure.core/seq {raw}) (clojure.core/first {raw}) {{}})) {raw})"
        )
    };
    assert_eq!(
        expanded.node.to_string(),
        format!(
            "(let* [seq__1 v map__2 {} m map__2 a (clojure.core/get map__2 :a 1) b (clojure.core/get map__2 :x/b) c (clojure.core/get map__2 :c) \
             d (clojure.core/get map__2 :x/d) e (clojure.core/get map__2 \"e\" \"none\") seq__3 (clojure.core/get map__2 :h) map__4 {} \
             f (clojure.core/get map__4 :g)] a)",
            coerce("seq__1"),
            coerce("seq__3")
        ),
        "each map value is coerced once; an outer :or does not reach a nested map pattern"
    );
}

#[test]
fn keyword_arguments_after_rest_are_accepted_and_coerced() {
    let pattern = "[a & {:keys [b]}]";
    assert!(validate(&form(pattern)).is_ok());
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    let source = "(fn [a & {:keys [b]}] b)";
    let expanded = expand_fn("fn", &items(source)[1..], form(source).span, &mut gensym)
        .unwrap()
        .unwrap()
        .node
        .to_string();
    // The rest parameter is destructured by an inner `let`, whose map pattern
    // coerces the keyword-argument seq (see the map-pattern test above).
    assert_eq!(
        expanded,
        "(clojure.core/fn [a & p__1] (clojure.core/let [{:keys [b]} p__1] b))"
    );
}

#[test]
fn syms_read_quoted_symbol_keys_with_the_family_namespace() {
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    let args = items("([{:syms [a x/b] :y/syms [c] :or {a 1}} v] a)");
    let expanded = expand_let(&args, form("x").span, &mut gensym)
        .unwrap()
        .unwrap()
        .node
        .to_string();
    for read in [
        "a (clojure.core/get map__2 (quote a) 1)",
        "b (clojure.core/get map__2 (quote x/b))",
        "c (clojure.core/get map__2 (quote y/c))",
    ] {
        assert!(expanded.contains(read), "{read} in {expanded}");
    }
}

//! Unit tests for prim_hints.rs.

use super::*;

fn form(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

/// The operands of the list `source`, after its head, and the head's name.
fn call(source: &str) -> (String, Vec<SForm>, Span) {
    let whole = form(source);
    let Form::List(items) = whole.node else {
        panic!("expected a list: {source}");
    };
    let Form::Symbol(head) = &items[0].node else {
        panic!("expected a symbol head: {source}");
    };
    (head.name.clone(), items[1..].to_vec(), whole.span)
}

/// The text of `(head args...)` expanded once, or `None` when unchanged.
fn expanded(source: &str) -> Option<String> {
    let (head, args, span) = call(source);
    expand(&head, &args, span)
        .expect("valid hints")
        .map(|form| form.node.to_string())
}

/// The code and the source text of the diagnostic `source` expands to.
fn rejected(source: &str) -> (&'static str, String, String) {
    let (head, args, span) = call(source);
    let diagnostic = expand(&head, &args, span).expect_err("rejected");
    let at = diagnostic.span.expect("diagnostic span");
    let text = source[at.start as usize..at.end as usize].to_owned();
    (diagnostic.code, diagnostic.message, text)
}

#[test]
fn hinted_parameters_are_rebound_to_their_coercions() {
    assert_eq!(
        expanded("(fn [^long n b ^double x] (f n b x))").as_deref(),
        Some(
            "(clojure.core/fn [n b x] (let* [n (clojure.core/long (if (clojure.core/char? n) \
             (clojure.core/num n) n)) x (clojure.core/double x)] (f n b x)))"
        )
    );
}

#[test]
fn a_vector_tag_coerces_the_result_in_a_loop_when_the_body_recurs() {
    assert_eq!(
        expanded("(fn ^double [a b] (if a (recur b nil) b))").as_deref(),
        Some("(clojure.core/fn [a b] (clojure.core/double (loop* [a a b b] (if a (recur b nil) b))))")
    );
    assert_eq!(
        expanded("(fn ^long [a] (g a) a)").as_deref(),
        Some("(clojure.core/fn [a] (clojure.core/unchecked-long (do (g a) a)))")
    );
}

#[test]
fn a_quoted_recur_needs_no_loop() {
    assert_eq!(
        expanded("(fn ^double [a] '(recur a))").as_deref(),
        Some("(clojure.core/fn [a] (clojure.core/double (do (quote (recur a)))))")
    );
}

#[test]
fn a_defn_name_tag_is_the_return_tag_of_untagged_arities() {
    assert_eq!(
        expanded("(defn ^:private ^double f ([x] x) (^long [x y] y) (^String [x y z] z))")
            .as_deref(),
        Some(
            "(clojure.core/defn ^{:private true} f ([x] (clojure.core/double (do x))) \
             ([x y] (clojure.core/unchecked-long (do y))) (^String [x y z] z))"
        )
    );
}

#[test]
fn an_attribute_map_tag_is_a_return_tag_too() {
    assert_eq!(
        expanded("(defn f \"doc\" {:tag double :added 1} [x] x)").as_deref(),
        Some("(clojure.core/defn f \"doc\" {:added 1} [x] (clojure.core/double (do x)))")
    );
}

#[test]
fn a_name_tag_does_not_limit_the_parameters() {
    assert_eq!(
        expanded("(defn ^double f [a b c d e & more] a)").as_deref(),
        Some("(clojure.core/defn f [a b c d e & more] (clojure.core/double (do a)))")
    );
}

#[test]
fn nothing_to_coerce_leaves_the_form_alone() {
    for source in [
        "(fn [a b] a)",
        "(fn [^int a ^String b] a)",
        "(defn ^String f [x] x)",
        "(defn f ([x] x) ([x y] y))",
        "(let [^long a 1] a)",
        "(fn [[^long a]] a)",
    ] {
        assert_eq!(expanded(source), None, "{source}");
    }
}

#[test]
fn a_second_expansion_finds_nothing_to_do() {
    for source in [
        "(defn ^long f [^double x] (recur x))",
        "(fn [^long n] n)",
        "(defn f {:tag double} [x] x)",
    ] {
        let once = expanded(source).expect("first expansion");
        assert_eq!(expanded(&once), None, "{once}");
    }
}

#[test]
fn a_primitive_method_takes_at_most_four_parameters() {
    assert_eq!(
        rejected("(defn f [^double a b c d e] a)"),
        (
            "E0118",
            "funções com hints primitivos aceitam no máximo 4 parâmetros".to_owned(),
            "[^double a b c d e]".to_owned()
        )
    );
    assert_eq!(
        rejected("(fn ^long [a b c d e] a)").2,
        "^long [a b c d e]".to_owned()
    );
    assert!(expanded("(fn [^long a b c d] a)").is_some());
}

#[test]
fn a_primitive_method_takes_no_rest_parameter() {
    assert_eq!(
        rejected("(fn ([x] x) ([^long a & more] a))"),
        (
            "E0118",
            "funções com hints primitivos não podem ser variádicas".to_owned(),
            "[^long a & more]".to_owned()
        )
    );
}

#[test]
fn validate_checks_every_method_form() {
    let methods = |source: &str| call(source).1;
    assert!(validate(&methods("(fn [^long a] a)")).is_ok());
    assert!(validate(&methods("(fn ([a] a) ([a b c d e] a))")).is_ok());
    let error = validate(&methods("(fn ([a] a) ([^long a b c d e] a))")).expect_err("five");
    assert_eq!(error.code, "E0118");
    let error = validate(&methods("(fn [^double a & r] a)")).expect_err("rest");
    assert_eq!(error.code, "E0118");
}

#[test]
fn defn_methods_rewrites_with_the_name_tag_and_keeps_the_prefix_out() {
    let (_, args, span) = call("(defn ^double f \"doc\" [^long x] x)");
    let mut gensym = |prefix: &str| prefix.to_owned();
    let methods = defn_methods(&args, span, &mut gensym)
        .expect("valid")
        .expect("coerced");
    let text: Vec<String> = methods.iter().map(|form| form.node.to_string()).collect();
    assert_eq!(
        text,
        [
            "[x]",
            "(clojure.core/double (do (let* [x (clojure.core/long (if (clojure.core/char? x) \
             (clojure.core/num x) x))] x)))"
        ]
    );
    let (_, args, span) = call("(defn f [x] x)");
    assert!(defn_methods(&args, span, &mut gensym)
        .expect("valid")
        .is_none());
}

#[test]
fn defn_methods_destructures_before_it_loops_over_the_parameters() {
    let (_, args, span) = call("(defn ^long f [[a] n] (if a (recur nil n) n))");
    let mut gensym = |prefix: &str| prefix.to_owned();
    let methods = defn_methods(&args, span, &mut gensym)
        .expect("valid")
        .expect("coerced");
    let text = methods[1].node.to_string();
    assert!(
        text.contains("(loop* [p__ p__ n n] (clojure.core/let [[a] p__]"),
        "{text}"
    );
}

#[test]
fn check_program_finds_a_rejected_method_outside_quoted_data() {
    let program = |source: &str| clojure_reader::read_all(0, source).expect("reader");
    assert!(check_program(&program("(def x '(fn [^long a b c d e] a)) (fn [a] a)")).is_ok());
    let error = check_program(&program("(let [f (clojure.core/fn [^long a & r] a)] f)"))
        .expect_err("variadic");
    assert_eq!(error.code, "E0118");
    let error =
        check_program(&program("(defn g \"doc\" [^double a b c d e] a)")).expect_err("five");
    assert_eq!(error.code, "E0118");
}

#[test]
fn expand_methods_destructures_first_then_coerces() {
    let (head, args, span) = call("(fn [[a] ^long n] n)");
    let mut gensym = |prefix: &str| prefix.to_owned();
    let first = expand_methods(&head, &args, span, &mut gensym)
        .expect("valid")
        .expect("destructured");
    assert!(
        first
            .node
            .to_string()
            .starts_with("(clojure.core/fn [p__ ^long n]"),
        "{}",
        first.node
    );
    let (head, args, span) = call(&first.node.to_string());
    let second = expand_methods(&head, &args, span, &mut gensym)
        .expect("valid")
        .expect("coerced");
    assert!(
        second
            .node
            .to_string()
            .starts_with("(clojure.core/fn [p__ n] (let* [n "),
        "{}",
        second.node
    );
}

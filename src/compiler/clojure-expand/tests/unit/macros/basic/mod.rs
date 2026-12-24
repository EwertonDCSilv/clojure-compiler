//! Unit tests for basic.rs.

use super::*;

/// The one-step expansion of macro call `source` as text, or `None`.
fn expanded(source: &str) -> Option<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let Form::List(items) = forms[0].node.strip_meta() else {
        panic!("not a call");
    };
    let Form::Symbol(op) = items[0].node.strip_meta() else {
        panic!("no operator");
    };
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    expand(&op.name, &items[1..], forms[0].span, &mut gensym).map(|f| f.node.to_string())
}

#[test]
fn when_forms_wrap_the_body_in_do() {
    assert_eq!(expanded("(when t a b)").as_deref(), Some("(if t (do a b))"));
    assert_eq!(expanded("(when t)").as_deref(), Some("(if t (do))"));
    assert_eq!(
        expanded("(when-not t a)").as_deref(),
        Some("(if t nil (do a))")
    );
    assert_eq!(expanded("(when)"), None);
}

#[test]
fn if_not_tests_the_negation_and_defaults_else_to_nil() {
    assert_eq!(
        expanded("(if-not t a b)").as_deref(),
        Some("(if (clojure.core/not t) a b)")
    );
    assert_eq!(
        expanded("(if-not t a)").as_deref(),
        Some("(clojure.core/if-not t a nil)")
    );
    assert_eq!(expanded("(if-not t a b c)"), None);
    assert_eq!(expanded("(if-not t)"), None);
}

#[test]
fn cond_tests_its_first_pair_and_rejects_odd_operands() {
    assert_eq!(
        expanded("(cond a 1 :else 2)").as_deref(),
        Some("(if a 1 (clojure.core/cond :else 2))")
    );
    assert_eq!(
        expanded("(cond a 1)").as_deref(),
        Some("(if a 1 (clojure.core/cond))")
    );
    assert_eq!(expanded("(cond)").as_deref(), Some("nil"));
    assert_eq!(expanded("(cond a)"), None);
    assert_eq!(expanded("(cond a 1 b)"), None);
}

#[test]
fn and_or_bind_the_first_operand_once() {
    assert_eq!(expanded("(and)").as_deref(), Some("true"));
    assert_eq!(expanded("(or)").as_deref(), Some("nil"));
    assert_eq!(expanded("(and x)").as_deref(), Some("x"));
    assert_eq!(
        expanded("(and (f) y)").as_deref(),
        Some("(clojure.core/let [and__1__auto__ (f)] (if and__1__auto__ (clojure.core/and y) and__1__auto__))")
    );
    assert_eq!(
        expanded("(or (f) y)").as_deref(),
        Some("(clojure.core/let [or__1__auto__ (f)] (if or__1__auto__ or__1__auto__ (clojure.core/or y)))")
    );
}

#[test]
fn threading_inserts_first_or_last() {
    assert_eq!(expanded("(-> x (f a) g)").as_deref(), Some("(g (f x a))"));
    assert_eq!(expanded("(->> x (f a) g)").as_deref(), Some("(g (f a x))"));
    assert_eq!(expanded("(-> x)").as_deref(), Some("x"));
    assert_eq!(expanded("(->)"), None);
}

#[test]
fn dissoc_nests_one_key_calls_and_keeps_the_primitive() {
    assert_eq!(expanded("(dissoc m)").as_deref(), Some("m"));
    assert_eq!(expanded("(dissoc m k)"), None);
    assert_eq!(expanded("(dissoc)"), None);
    assert_eq!(
        expanded("(dissoc m a b)").as_deref(),
        Some("(clojure.core/dissoc (clojure.core/dissoc m a) b)")
    );
}

#[test]
fn doto_threads_the_bound_object_and_returns_it() {
    assert_eq!(
        expanded("(doto (o) (f a) g)").as_deref(),
        Some("(clojure.core/let [G__1 (o)] (f G__1 a) (g G__1) G__1)")
    );
    assert_eq!(expanded("(doto)"), None);
}

#[test]
fn other_names_are_not_basic_macros() {
    assert_eq!(expanded("(when-let [a b] a)"), None);
    assert_eq!(expanded("(f a)"), None);
}

#[test]
fn every_generated_form_takes_the_call_span() {
    let forms = clojure_reader::read_all(0, "  (when t a)").expect("reader");
    let Form::List(items) = &forms[0].node else {
        panic!("call")
    };
    let mut gensym = |p: &str| p.to_string();
    let out = expand("when", &items[1..], forms[0].span, &mut gensym).expect("expands");
    assert_eq!(out.span, forms[0].span);
    let Form::List(parts) = &out.node else {
        panic!("list")
    };
    assert_eq!(parts[0].span, forms[0].span);
    assert_eq!(parts[2].span, forms[0].span);
}

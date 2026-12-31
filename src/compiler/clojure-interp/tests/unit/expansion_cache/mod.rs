//! Unit tests for expansion_cache.rs.

use super::*;
use clojure_syntax::Form;
use clojure_value::Value;

/// The forms of `source`, read by the interpreter's reader.
fn forms(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reads")
}

/// The operands of the list form `form`.
fn operands(form: &SForm) -> &[SForm] {
    match &form.node {
        Form::List(items) => &items[1..],
        _ => panic!("a list form"),
    }
}

/// The value of a cache call that must succeed.
fn ok<T>(result: Result<T, Control>) -> T {
    result.unwrap_or_else(|_| panic!("expands"))
}

/// The printed value of `source` evaluated by a fresh interpreter with the core.
fn eval(source: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core");
    clojure_value::pr_str(&it.eval_source("t.clj", source).expect("evaluates"))
}

#[test]
fn a_form_evaluated_again_reuses_its_expansion_and_generated_names() {
    let mut it = Interp::new();
    let read = forms("(when-let [x 1] x)");
    let args = operands(&read[0]);
    let first = ok(it.shared_expansion("when-let", args, read[0].span));
    let again = ok(it.shared_expansion("when-let", args, read[0].span));
    assert!(Rc::ptr_eq(&first, &again));
    assert_eq!(it.expansions.len(), 1);
}

#[test]
fn an_equal_form_elsewhere_or_another_head_builds_its_own_expansion() {
    let mut it = Interp::new();
    let read = forms("(when-let [x 1] x) (when-let [x 1] x)");
    let first = it.shared_expansion("when-let", operands(&read[0]), read[0].span);
    let other = it.shared_expansion("when-let", operands(&read[1]), read[1].span);
    assert!(!Rc::ptr_eq(&ok(first), &ok(other)));
    let source = Source::of("when-let", operands(&read[0]), read[0].span);
    assert!(source.is("when-let", operands(&read[0]), read[0].span));
    assert!(!source.is("when-some", operands(&read[0]), read[0].span));
    assert!(!source.is("when-let", operands(&read[0]), read[1].span));
    assert!(!source.is("when-let", &operands(&read[0])[1..], read[0].span));
}

#[test]
fn a_destructuring_form_is_cached_and_a_simple_one_is_not() {
    let mut it = Interp::new();
    let read = forms("(let [[a] [1]] a) (let [a 1] a)");
    let pattern = it.destructuring_expansion("let", operands(&read[0]), read[0].span);
    assert!(ok(pattern).is_some());
    let simple = it.destructuring_expansion("let", operands(&read[1]), read[1].span);
    assert!(ok(simple).is_none());
    assert_eq!(it.expansions.len(), 1);
    let other = it.destructuring_expansion("if", operands(&read[0]), read[0].span);
    assert!(ok(other).is_none());
}

#[test]
fn closures_of_one_fn_form_share_its_methods() {
    let source = "(let [make (fn [] (fn [x] x)) a (make) b (make)] [a b])";
    let mut it = crate::test_support::with_core().expect("core");
    let Value::Vector(pair) = it.eval_source("t.clj", source).expect("evaluates") else {
        panic!("a vector");
    };
    let methods = |value: &Value| match value {
        Value::Fn(closure) => Rc::clone(&closure.methods),
        _ => panic!("a closure"),
    };
    let (a, b) = (pair.get(0).expect("a"), pair.get(1).expect("b"));
    assert!(Rc::ptr_eq(&methods(a), &methods(b)));
}

#[test]
fn a_redefined_user_macro_is_expanded_again() {
    let source = "(defmacro m [] 1) (defn f [] (m)) (def one (f)) \
                  (defmacro m [] 2) [one (f)]";
    assert_eq!(eval(source), "[1 2]");
}

#[test]
fn a_malformed_form_fails_on_every_evaluation() {
    let mut it = Interp::new();
    let read = forms("(when-let [x] x)");
    for _ in 0..2 {
        assert!(it
            .shared_expansion("when-let", operands(&read[0]), read[0].span)
            .is_err());
    }
    assert_eq!(it.expansions.len(), 0);
}

#[test]
fn a_full_cache_starts_over() {
    let mut cache = ExpansionCache::default();
    let read = forms("(when 1 2)");
    let expanded = Rc::new(read[0].clone());
    for slot in 0..CAPACITY {
        let source = Source::of("when", &[], read[0].span);
        cache
            .expansions
            .insert((slot, 0), (source, Rc::clone(&expanded)));
    }
    cache.remember_expansion("when", operands(&read[0]), read[0].span, &expanded);
    assert_eq!(cache.len(), 1);
    assert!(cache
        .expansion("when", operands(&read[0]), read[0].span)
        .is_some());
}

#[test]
fn an_empty_vector_literal_is_not_cached() {
    let mut it = Interp::new();
    let read = forms("[]");
    assert!(it.constant_vector(&[], read[0].span).is_none());
    assert!(it.expansions.literals.is_empty());
}

#[test]
fn a_full_literal_table_starts_over_without_the_expansions() {
    let mut cache = ExpansionCache::default();
    let read = forms("(when 1 2) [1 2]");
    let expanded = Rc::new(read[0].clone());
    cache.remember_expansion("when", operands(&read[0]), read[0].span, &expanded);
    let vector = Value::Vector(PVec::from(vec![Value::Int(1)]));
    for slot in 0..CAPACITY {
        let source = Source::of(VECTOR_LITERAL, &[], read[1].span);
        cache.literals.insert((slot, 0), (source, vector.clone()));
    }
    assert_eq!(cache.len(), 1);
    let Form::Vector(items) = &read[1].node else {
        panic!("a vector form");
    };
    cache.remember_literal(items, read[1].span, &vector);
    assert_eq!(cache.literals.len(), 1);
    assert!(cache
        .expansion("when", operands(&read[0]), read[0].span)
        .is_some());
}

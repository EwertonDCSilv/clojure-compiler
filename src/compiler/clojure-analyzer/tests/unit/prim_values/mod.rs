//! Unit tests for prim_values.rs.

use super::*;

#[test]
fn every_variadic_source_reads_as_one_fn_form() {
    for prim in [
        Prim::Add,
        Prim::Mul,
        Prim::Sub,
        Prim::Str,
        Prim::Vector,
        Prim::List,
        Prim::HashMap,
        Prim::HashSet,
        Prim::SortedMap,
        Prim::SortedSet,
        Prim::Conj,
        Prim::Dissoc,
        Prim::Eq,
        Prim::Lt,
        Prim::Le,
        Prim::Gt,
        Prim::Ge,
    ] {
        let source = variadic_value_source(prim).expect("variadic source");
        let forms = clojure_reader::read_all(0, source).expect(source);
        assert_eq!(forms.len(), 1, "{source}");
        assert!(source.starts_with("(clojure.core/fn "), "{source}");
    }
    assert_eq!(variadic_value_source(Prim::Inc), None);
    assert_eq!(variadic_value_source(Prim::Println), None);
}

/// Every symbol of `form` that is not namespace-qualified.
fn unqualified_symbols(form: &SForm, out: &mut Vec<String>) {
    match &form.node {
        Form::Symbol(name) if name.ns.is_none() => out.push(name.name.clone()),
        Form::List(items) | Form::Vector(items) | Form::Set(items) => {
            items.iter().for_each(|item| unqualified_symbols(item, out));
        }
        _ => {}
    }
}

#[test]
fn variadic_sources_name_primitives_through_clojure_core() {
    // A program may define its own `list` or `+`; the value function of the
    // core primitive is analyzed in the program's namespace (#982).
    for prim in [
        Prim::Add,
        Prim::Mul,
        Prim::Sub,
        Prim::Str,
        Prim::Vector,
        Prim::List,
        Prim::HashMap,
        Prim::HashSet,
        Prim::Conj,
        Prim::Dissoc,
        Prim::Eq,
        Prim::Lt,
        Prim::Le,
        Prim::Gt,
        Prim::Ge,
    ] {
        let source = variadic_value_source(prim).expect("variadic source");
        let form = clojure_reader::read_all(0, source).expect(source).remove(0);
        let mut symbols = Vec::new();
        unqualified_symbols(&form, &mut symbols);
        let prims: Vec<_> = symbols
            .iter()
            .filter(|name| crate::primitives::prim_of(name).is_some())
            .collect();
        assert!(prims.is_empty(), "{source}: {prims:?}");
    }
}

#[test]
fn variadic_sources_name_core_macros_through_clojure_core() {
    // A namespace may `(:refer-clojure :exclude [fn let loop])`, as
    // schema.core does; the value function still expands (#1349).
    for prim in [
        Prim::Add,
        Prim::Str,
        Prim::Conj,
        Prim::Eq,
        Prim::Lt,
        Prim::Ge,
    ] {
        let source = variadic_value_source(prim).expect("variadic source");
        let form = clojure_reader::read_all(0, source).expect(source).remove(0);
        let mut symbols = Vec::new();
        unqualified_symbols(&form, &mut symbols);
        let macros: Vec<_> = symbols
            .iter()
            .filter(|name| matches!(name.as_str(), "fn" | "let" | "loop"))
            .collect();
        assert!(macros.is_empty(), "{source}: {macros:?}");
    }
}

#[test]
fn respan_moves_every_node_to_the_use_site() {
    let span = Span::new(7, 1, 2);
    let form = clojure_reader::read_all(0, "(f [a {b c}] #{d})")
        .unwrap()
        .remove(0);
    let moved = respan(form, span);
    assert_eq!(moved.span, span);
    let Form::List(items) = &moved.node else {
        panic!("list")
    };
    assert!(items.iter().all(|item| item.span == span));
}

#[test]
fn conj_outside_arity_two_rewrites_to_binary_calls() {
    let span = Span::point(0, 0);
    let args = |source: &str| clojure_reader::read_all(0, source).expect("reader");
    let text = |source: &str| conj_call_form(&args(source), span).node.to_string();
    assert_eq!(text(""), "[]");
    assert_eq!(text("coll"), "coll");
    assert_eq!(text("c a"), "(clojure.core/conj c a)");
    assert_eq!(
        text("c a b"),
        "(clojure.core/conj (clojure.core/conj c a) b)"
    );
    assert!(variadic_value_source(Prim::Conj).is_some_and(|s| s.contains("([] [])")));
}

#[test]
fn calls_a_primitive_cannot_take_become_core_function_calls() {
    let span = Span::point(0, 0);
    let args = |source: &str| clojure_reader::read_all(0, source).expect("reader");
    let text = |prim, source: &str| {
        rewritten_call_form(prim, &args(source), span).map(|form| form.node.to_string())
    };
    assert_eq!(
        text(Prim::HashMap, ":a"),
        Some("(clojure.core/array-map :a)".into())
    );
    assert_eq!(
        text(Prim::HashMap, ":a 1 :b"),
        Some("(clojure.core/array-map :a 1 :b)".into())
    );
    assert_eq!(text(Prim::HashMap, ":a 1"), None);
    assert_eq!(
        text(Prim::SortedMap, ":a"),
        Some("(clojure.core/sorted-map-by nil :a)".into())
    );
    assert_eq!(text(Prim::SortedMap, ":a 1"), None);
    assert_eq!(text(Prim::HashMap, ""), None);
    assert_eq!(
        text(Prim::Conj, "c a b"),
        Some("(clojure.core/conj (clojure.core/conj c a) b)".into())
    );
    assert_eq!(text(Prim::Conj, "c a"), None);
    assert_eq!(text(Prim::Vector, "a"), None);
}

#[test]
fn only_chained_comparisons_outside_arity_two_call_the_variadic_function() {
    for prim in [Prim::Eq, Prim::Lt, Prim::Le, Prim::Gt, Prim::Ge] {
        for argc in [1, 3, 4, 9] {
            assert!(calls_variadic_comparison(prim, argc), "{prim:?} {argc}");
        }
        assert!(!calls_variadic_comparison(prim, 0), "{prim:?} 0");
        assert!(!calls_variadic_comparison(prim, 2), "{prim:?} 2");
    }
    for prim in [Prim::Compare, Prim::Max, Prim::Add, Prim::Conj] {
        assert!(!calls_variadic_comparison(prim, 3), "{prim:?}");
    }
}

#[test]
fn variadic_str_appends_to_one_builder() {
    let source = variadic_value_source(Prim::Str).expect("str source");
    assert!(source.contains("(clojure.core/__cljn-sb-new 16)"));
    assert!(source.contains("(clojure.core/__cljn-sb-to-string sb)"));
    assert!(!source.contains("(fn [x y] (clojure.core/str x y))"));
}

//! Public reader-resolution contracts, independent of parser syntax features.

use clojure_reader::{read_all, ReaderContext, Resolver};
use clojure_span::Span;
use clojure_syntax::{Form, Name};

fn assert_fixture(context: ReaderContext<'_>, input: &str, expected: &str) {
    let actual = read_all(7, input)
        .unwrap()
        .iter()
        .map(|form| match &form.node {
            Form::Symbol(name) => context.resolve_symbol(name).to_string(),
            other => panic!("fixture must contain symbols, got {other}"),
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(actual, expected.trim_end());
}

#[test]
fn namespace_fixture_resolves_explicit_vars_and_class_identities() {
    let resolver = Resolver::new("demo.app")
        .with_var(
            Name::simple("mapped"),
            Name::qualified("clojure.core", "map"),
        )
        .with_class(Name::simple("String"), Name::simple("java.lang.String"));
    assert_eq!(resolver.current_namespace(), "demo.app");
    assert_eq!(resolver.resolve_var(&Name::simple("absent")), None);
    assert_eq!(resolver.resolve_class(&Name::simple("absent")), None);
    assert_fixture(
        ReaderContext::Resolved(&resolver),
        include_str!("fixtures/context/namespace.clj"),
        include_str!("fixtures/context/namespace.expected.edn"),
    );
}

#[test]
fn alias_fixture_expands_known_aliases_and_preserves_literal_namespaces() {
    let resolver = Resolver::new("demo.app").with_alias("s", "clojure.string");
    assert_eq!(resolver.resolve_alias("s"), Some("clojure.string"));
    assert_eq!(resolver.resolve_alias("absent"), None);
    let context = ReaderContext::Resolved(&resolver);
    assert_fixture(
        context,
        include_str!("fixtures/context/alias.clj"),
        include_str!("fixtures/context/alias.expected.edn"),
    );
    let span = Span::new(7, 4, 15);
    assert_eq!(context.resolve_namespace(None, span).unwrap(), "demo.app");
    assert_eq!(
        context.resolve_namespace(Some("s"), span).unwrap(),
        "clojure.string"
    );
    let error = context.resolve_namespace(Some("absent"), span).unwrap_err();
    assert_eq!(error.code, "E0024");
    assert_eq!(error.span, Some(span));
    assert_eq!(error.message, "alias de namespace desconhecido `absent`");
}

#[test]
fn absent_context_fixture_stays_structural_and_rejects_required_resolution() {
    let context = ReaderContext::Structural;
    assert_fixture(
        context,
        include_str!("fixtures/context/absent.clj"),
        include_str!("fixtures/context/absent.expected.edn"),
    );
    let span = Span::new(3, 0, 5);
    for alias in [None, Some("s")] {
        let error = context.resolve_namespace(alias, span).unwrap_err();
        assert_eq!(error.code, "E0023");
        assert_eq!(error.span, Some(span));
        assert_eq!(
            error.message,
            "resolução de namespace requer contexto do reader"
        );
    }
}

#[test]
fn resolution_snapshots_are_isolated_and_deterministic_across_threads() {
    let original = Resolver::new("first").with_alias("s", "first.string");
    let derived = original.clone().with_alias("s", "second.string");
    assert_eq!(original.resolve_alias("s"), Some("first.string"));
    assert_eq!(derived.resolve_alias("s"), Some("second.string"));
    std::thread::scope(|scope| {
        for resolver in [&original, &derived] {
            scope.spawn(move || {
                let context = ReaderContext::Resolved(resolver);
                for _ in 0..100 {
                    assert_eq!(
                        context
                            .resolve_symbol(&Name::qualified("s", "join"))
                            .ns
                            .as_deref(),
                        resolver.resolve_alias("s"),
                    );
                }
            });
        }
    });
    assert_eq!(
        ReaderContext::Structural.resolve_symbol(&Name::simple("x")),
        Name::simple("x")
    );
}

#[test]
fn class_identity_precedes_var_and_alias_resolution_is_separate_from_var_lookup() {
    let resolver = Resolver::new("demo")
        .with_alias("s", "clojure.string")
        .with_var(Name::simple("String"), Name::qualified("demo", "String"))
        .with_class(Name::simple("String"), Name::simple("java.lang.String"))
        .with_var(Name::qualified("s", "x"), Name::qualified("other", "y"));
    let context = ReaderContext::Resolved(&resolver);
    assert_eq!(
        context.resolve_symbol(&Name::simple("String")),
        Name::simple("java.lang.String")
    );
    assert_eq!(
        context.resolve_symbol(&Name::qualified("s", "x")),
        Name::qualified("clojure.string", "x")
    );
    assert_eq!(
        resolver.resolve_var(&Name::qualified("s", "x")),
        Some(&Name::qualified("other", "y"))
    );
}

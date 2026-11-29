//! Auto-keyword grammar, fixed snapshots and static source namespace contracts.

use clojure_reader::{read_all, read_all_with_context, read_source, ReaderContext, Resolver};
use clojure_span::Span;
use clojure_syntax::{Form, Name};

#[test]
fn fixed_context_matches_pinned_jvm_valid_fixture() {
    let resolver = Resolver::new("company.demo").with_alias("a", "example.target");
    let forms = read_all_with_context(
        7,
        include_str!("fixtures/auto_keywords/valid.clj"),
        ReaderContext::Resolved(&resolver),
    )
    .unwrap();
    let expected = include_str!("fixtures/auto_keywords/valid.expected.txt")
        .lines()
        .map(|line| {
            let (namespace, name) = line.strip_prefix(':').unwrap().split_once('/').unwrap();
            Form::Keyword(Name::qualified(namespace, name))
        })
        .collect::<Vec<_>>();
    assert_eq!(
        forms.iter().map(|f| &f.node).collect::<Vec<_>>(),
        expected.iter().collect::<Vec<_>>()
    );
    let forms = read_all_with_context(
        7,
        "(ns ignored) ::local symbol",
        ReaderContext::Resolved(&resolver),
    )
    .unwrap();
    assert_eq!(
        forms[1].node,
        Form::Keyword(Name::qualified("company.demo", "local"))
    );
    assert_eq!(forms[2].node, Form::sym("symbol"));
}

#[test]
fn malformed_tokens_and_missing_aliases_have_full_spans() {
    let resolver = Resolver::new("company.demo").with_alias("a", "example.target");
    for line in include_str!("fixtures/auto_keywords/invalid.txt").lines() {
        let (token, code) = line.split_once(' ').unwrap();
        let error = read_all_with_context(3, token, ReaderContext::Resolved(&resolver))
            .unwrap_err()
            .items
            .remove(0);
        assert_eq!(error.code, code, "{token}");
        assert_eq!(
            error.span,
            Some(Span::new(3, 0, token.len() as u32)),
            "{token}"
        );
    }
    let error = read_all_with_context(3, "::ação/missing", ReaderContext::Resolved(&resolver))
        .unwrap_err()
        .items
        .remove(0);
    assert_eq!(error.code, "E0024");
    assert_eq!(error.span, Some(Span::new(3, 0, 16)));
}

#[test]
fn structural_mode_requires_context_and_never_interprets_namespace_declarations() {
    let error = read_all(5, "::local").unwrap_err().items.remove(0);
    assert_eq!(error.code, "E0023");
    assert_eq!(error.span, Some(Span::new(5, 0, 7)));
    let error = read_all(5, "(ns ignored) ::local")
        .unwrap_err()
        .items
        .remove(0);
    assert_eq!(error.code, "E0023");
    assert_eq!(error.span, Some(Span::new(5, 13, 20)));
    assert_eq!(
        read_all(5, ":literal/name").unwrap()[0].node,
        Form::Keyword(Name::qualified("literal", "name"))
    );
}

#[test]
fn source_context_changes_only_after_real_top_level_namespace_declarations() {
    let source = "::before #_(ns discarded) '(ns quoted) (do (ns nested)) (ns one (:require [lib :as a])) ::a/x (ns two) ::x (ns one) ::a/y";
    let resolver = Resolver::new("initial");
    let forms = read_source(8, source, &resolver).unwrap();
    let keywords = forms
        .iter()
        .filter_map(|f| {
            if let Form::Keyword(k) = &f.node {
                Some(k.to_string())
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(keywords, ["initial/before", "lib/x", "two/x", "lib/y"]);
    assert_eq!(resolver.current_namespace(), "initial");
    assert_eq!(resolver.resolve_alias("a"), None);
    let error = read_source(
        8,
        "(ns one (:require [lib :as a])) (ns two) ::a/x",
        &resolver,
    )
    .unwrap_err()
    .items
    .remove(0);
    assert_eq!(error.code, "E0024");
    let error = read_source(8, "::a/x", &resolver)
        .unwrap_err()
        .items
        .remove(0);
    assert_eq!(error.code, "E0024");
}

#[test]
fn source_prefix_libspecs_metadata_and_alias_only_specs_are_static() {
    let forms = read_source(0, "(ns ^:private prefix.demo \"doc\" {:data 1} (:require (clojure [string :as s] [set :as-alias sets]))) [::s/k ::sets/k]", &Resolver::new("user")).unwrap();
    assert_eq!(
        forms[1].node.to_string(),
        "[:clojure.string/k :clojure.set/k]"
    );
    let error = read_source(
        0,
        "(ns demo (:require clojure.string)) ::clojure.string/k",
        &Resolver::new("user"),
    )
    .unwrap_err()
    .items
    .remove(0);
    assert_eq!(error.code, "E0024");
    let forms = read_source(0, "(ns a) [::k #{::k} {::k ::v}]", &Resolver::new("user")).unwrap();
    assert_eq!(forms[1].node.to_string(), "[:a/k #{:a/k} {:a/k :a/v}]");
}

#[test]
fn nonliteral_declarations_do_not_invent_a_namespace_or_alias() {
    let initial = Resolver::new("initial");
    let forms = read_source(0, "(ns) (ns 42) ::local", &initial).unwrap();
    assert_eq!(forms.last().unwrap().node.to_string(), ":initial/local");
    let source = "(ns demo (:import java.lang.String) (:require [] [42] [lib :as :keyword] [lib :as bad/name] () (42 [lib :as a]))) ::local";
    let forms = read_source(0, source, &initial).unwrap();
    assert_eq!(forms.last().unwrap().node.to_string(), ":demo/local");
    let error = read_source(0, &source.replace("::local", "::a/value"), &initial)
        .unwrap_err()
        .items
        .remove(0);
    assert_eq!(error.code, "E0024");
}

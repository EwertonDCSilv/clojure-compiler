//! Syntax-quote expansion contracts at the public reader boundary.

use clojure_reader::{read_source, Resolver};

fn dump(source: &str) -> String {
    read_source(7, source, &Resolver::new("demo"))
        .unwrap()
        .iter()
        .map(|form| form.node.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn syntax_quote_list_vector_and_unquote_expansion() {
    assert_eq!(dump("`(x ~y ~@zs)"), "(clojure.core/seq (clojure.core/concat (clojure.core/list (quote demo/x)) (clojure.core/list y) zs))");
    assert_eq!(dump("`[x ~y ~@zs]"), "(clojure.core/apply clojure.core/vector (clojure.core/seq (clojure.core/concat (clojure.core/list (quote demo/x)) (clojure.core/list y) zs)))");
}

#[test]
fn syntax_quote_scalars_empty_collections_and_outside_unquote() {
    assert_eq!(
        dump("`nil `true `false `42 `:k"),
        "(quote nil)\n(quote true)\n(quote false)\n42\n:k"
    );
    assert_eq!(dump("`()"), "(clojure.core/list)");
    assert_eq!(
        dump("`[]"),
        "(clojure.core/apply clojure.core/vector (clojure.core/seq (clojure.core/concat)))"
    );
    assert_eq!(
        dump("~x ~@xs"),
        "(clojure.core/unquote x)\n(clojure.core/unquote-splicing xs)"
    );
}

#[test]
fn syntax_quote_preserves_explicit_metadata() {
    assert_eq!(dump("`^:flag x"), "(clojure.core/with-meta (quote demo/x) (clojure.core/apply clojure.core/hash-map (clojure.core/seq (clojure.core/concat (clojure.core/list :flag) (clojure.core/list (quote true))))))");
}

#[test]
fn source_resolution_tracks_static_bindings_without_leaking_namespaces() {
    let source = "(ns a (:require [my.lib :as m :refer [remote]]) (:import java.time.Instant (java.util Date)))\n(def map 1)\n`[map m/f remote Instant. Date/from]\n(ns b)\n`[map remote Date]\n(ns a)\n`[map remote Date]";
    let forms = read_source(0, source, &Resolver::new("user").with_clojure_core()).unwrap();
    let dump = |index: usize| forms[index].node.to_string();
    for expected in [
        "(quote a/map)",
        "(quote my.lib/f)",
        "(quote my.lib/remote)",
        "(quote java.time.Instant.)",
        "(quote java.util.Date/from)",
    ] {
        assert!(
            dump(2).contains(expected),
            "missing {expected}: {}",
            dump(2)
        );
    }
    for expected in [
        "(quote clojure.core/map)",
        "(quote b/remote)",
        "(quote b/Date)",
    ] {
        assert!(
            dump(4).contains(expected),
            "missing {expected}: {}",
            dump(4)
        );
    }
    assert!(dump(6).contains("(quote a/map)"));
    assert!(dump(6).contains("(quote java.util.Date)"));
}

#[test]
fn source_resolution_honors_core_exclusions_and_renamed_refers() {
    let source = "(ns a (:refer-clojure :exclude [map] :rename {inc increase}) (:require [my.lib :refer [f] :rename {f remote}])) `[map inc increase f remote]";
    let forms = read_source(0, source, &Resolver::new("user").with_clojure_core()).unwrap();
    let result = forms[1].node.to_string();
    for expected in [
        "(quote a/map)",
        "(quote a/inc)",
        "(quote clojure.core/inc)",
        "(quote a/f)",
        "(quote my.lib/f)",
    ] {
        assert!(result.contains(expected), "missing {expected}: {result}");
    }
}

#[test]
fn source_resolution_honors_core_exclusions_written_as_a_list() {
    let source = "(ns a (:refer-clojure :exclude (map update))) `[map update inc]";
    let forms = read_source(0, source, &Resolver::new("user").with_clojure_core()).unwrap();
    let result = forms[1].node.to_string();
    for expected in [
        "(quote a/map)",
        "(quote a/update)",
        "(quote clojure.core/inc)",
    ] {
        assert!(result.contains(expected), "missing {expected}: {result}");
    }
}

#[test]
fn source_resolution_reads_aliases_of_prefix_vectors_and_lists() {
    let source = "(ns a (:require [clojure [set :as s] [string :as str]] (clojure [walk :as w]))) `[s/union str/join w/walk]";
    let forms = read_source(0, source, &Resolver::new("user").with_clojure_core()).unwrap();
    let result = forms[1].node.to_string();
    for expected in [
        "(quote clojure.set/union)",
        "(quote clojure.string/join)",
        "(quote clojure.walk/walk)",
    ] {
        assert!(result.contains(expected), "missing {expected}: {result}");
    }
}

fn canonicalize(
    form: &mut clojure_syntax::SForm,
    identities: &mut std::collections::BTreeMap<String, String>,
) {
    use clojure_syntax::Form;
    match &mut form.node {
        Form::Symbol(symbol) => {
            if let Some(base) = symbol.name.strip_suffix("__auto__") {
                if let Some((stem, ordinal)) = base.rsplit_once("__") {
                    if !ordinal.is_empty()
                        && ordinal.chars().all(|c| c.is_ascii_digit() || c == '_')
                    {
                        let next = identities.len();
                        let name = identities
                            .entry(symbol.name.clone())
                            .or_insert_with(|| format!("{stem}__g{next}__auto__"));
                        symbol.name = name.clone();
                    }
                }
            }
        }
        Form::List(items) | Form::Vector(items) | Form::Set(items) => {
            for item in items {
                canonicalize(item, identities);
            }
        }
        Form::Map(pairs) => {
            for (key, value) in pairs {
                canonicalize(key, identities);
                canonicalize(value, identities);
            }
        }
        Form::Meta { meta, form } => {
            canonicalize(meta, identities);
            canonicalize(form, identities);
        }
        _ => {}
    }
}

#[test]
fn expansion_matches_pinned_jvm_fixture_with_bijective_gensym_renaming() {
    use clojure_reader::{read_all_with_context, ReaderContext};
    use clojure_syntax::Name;
    let resolver = Resolver::new("demo")
        .with_alias("a", "aliased.lib")
        .with_class(Name::simple("String"), Name::simple("java.lang.String"))
        .with_var(Name::simple("map"), Name::qualified("clojure.core", "map"));
    let mut forms = read_all_with_context(
        3,
        include_str!("fixtures/syntax_quote/valid.clj"),
        ReaderContext::Resolved(&resolver),
    )
    .unwrap();
    let mut identities = std::collections::BTreeMap::new();
    for form in &mut forms {
        canonicalize(form, &mut identities);
    }
    let actual = forms.iter().map(|f| f.node.to_string()).collect::<Vec<_>>();
    let expected = include_str!("fixtures/syntax_quote/valid.expected.txt")
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(actual.len(), 48);
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(actual, expected, "JVM fixture form {}", index + 1);
    }
}

#[test]
fn invalid_templates_have_stable_diagnostics_and_in_bounds_utf8_spans() {
    for line in include_str!("fixtures/syntax_quote/invalid.txt").lines() {
        let (source, code) = line.rsplit_once(' ').unwrap();
        let error = read_source(5, source, &Resolver::new("demo"))
            .unwrap_err()
            .items
            .remove(0);
        assert_eq!(error.code, code, "{source}");
        let span = error.span.unwrap();
        assert_eq!(span.source, 5);
        assert!(
            span.start <= span.end && span.end as usize <= source.len(),
            "{source}: {span:?}"
        );
        assert!(
            source.is_char_boundary(span.start as usize)
                && source.is_char_boundary(span.end as usize)
        );
    }
    let error = read_source(5, "`~@ação", &Resolver::new("demo"))
        .unwrap_err()
        .items
        .remove(0);
    assert_eq!(error.code, "E0026");
    assert_eq!(error.span, Some(clojure_span::Span::new(5, 1, 9)));
}

#[test]
fn generated_spans_and_gensyms_are_deterministic_and_source_local() {
    use clojure_syntax::{Form, SForm};
    let source = "`[ação# ação# ~ação]";
    let resolver = Resolver::new("demo");
    let forms = read_source(7, source, &resolver).unwrap();
    assert_eq!(forms, read_source(7, source, &resolver).unwrap());
    assert_ne!(
        forms[0].node.to_string(),
        read_source(8, source, &resolver).unwrap()[0]
            .node
            .to_string()
    );
    assert_eq!(
        forms[0].span,
        clojure_span::Span::new(7, 0, source.len() as u32)
    );
    fn check(form: &SForm, source: &str, unquoted: &mut bool) {
        let span = form.span;
        assert_eq!(span.source, 7);
        assert!(span.start <= span.end && span.end as usize <= source.len());
        assert!(
            source.is_char_boundary(span.start as usize)
                && source.is_char_boundary(span.end as usize)
        );
        if let Form::Symbol(name) = &form.node {
            if name.to_string() == "ação" {
                assert_eq!(&source[span.start as usize..span.end as usize], "ação");
                *unquoted = true;
            }
        }
        if let Form::List(items) = &form.node {
            for item in items {
                check(item, source, unquoted);
            }
        }
    }
    let mut unquoted = false;
    check(&forms[0], source, &mut unquoted);
    assert!(unquoted);
}

#[test]
fn explicit_core_profile_preserves_caller_overrides_and_plain_resolver_is_empty() {
    use clojure_syntax::Name;
    let name = Name::simple("map");
    assert_eq!(Resolver::new("demo").resolve_var(&name), None);
    let resolver = Resolver::new("demo")
        .with_var(name.clone(), Name::qualified("local", "map"))
        .with_clojure_core();
    assert_eq!(
        resolver.resolve_var(&name),
        Some(&Name::qualified("local", "map"))
    );
    for special in include_str!("../data/clojure-1.12.5-specials.txt").lines() {
        assert_eq!(dump(&format!("`{special}")), format!("(quote {special})"));
    }
}

#[test]
fn invalid_metadata_cannot_hide_inside_unquote_or_precede_missing_operands() {
    for source in ["`^42 ~x", "`[^42 ~x]", "`^42", "`~^42 x"] {
        let error = read_source(0, source, &Resolver::new("demo"))
            .unwrap_err()
            .items
            .remove(0);
        assert_eq!(error.code, "E0027", "{source}");
    }
}

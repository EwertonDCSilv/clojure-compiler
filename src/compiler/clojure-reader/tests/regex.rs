//! Opaque regex tokens, JVM lexical escapes, round-trip and source-span contracts.

use clojure_reader::{read_all, read_source, Resolver};
use clojure_span::Span;

#[test]
fn regex_literals_remain_distinct_from_strings_and_round_trip_verbatim() {
    let source = include_str!("fixtures/regex/valid.clj");
    let forms = read_all(7, source).unwrap();
    assert_eq!(forms.len(), 17);
    let expected = include_str!("fixtures/regex/valid.expected.txt")
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(
        forms.iter().map(|f| f.node.to_string()).collect::<Vec<_>>(),
        expected
    );
    for form in &forms {
        assert_eq!(form.node.kind(), "regex");
        let literal = &source[form.span.start as usize..form.span.end as usize];
        assert_eq!(form.node.to_string(), literal);
        assert_eq!(read_all(9, literal).unwrap()[0].node, form.node);
        assert_eq!(form.span.source, 7);
    }
    assert_ne!(
        read_all(0, r##"#"a""##).unwrap()[0].node,
        read_all(0, r#""a""#).unwrap()[0].node
    );
}

#[test]
fn regex_escapes_and_literal_newlines_are_not_string_decoded() {
    for source in [r##"#"\q\n\u0041""##, "#\"line\nfeed\"", "#\"line\\\nfeed\""] {
        let form = read_all(3, source).unwrap().remove(0);
        assert_eq!(form.node.kind(), "regex");
        assert_eq!(form.node.to_string(), source);
        assert_eq!(form.span, Span::new(3, 0, source.len() as u32));
    }
}

#[test]
fn unterminated_regex_and_dangling_escape_have_full_token_spans() {
    for source in ["#\"", "#\"ação", "#\"abc\\", "#\"escaped\\\""] {
        let error = read_all(5, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0028", "{source}");
        assert_eq!(error.span, Some(Span::new(5, 0, source.len() as u32)));
    }
}

#[test]
fn regex_is_atomic_to_placeholders_and_quoted_as_data_in_syntax_quote() {
    let forms = read_source(0, r##"`#"\d+" #(#"%2" %)"##, &Resolver::new("demo")).unwrap();
    assert_eq!(forms[0].node.to_string(), r##"(quote #"\d+")"##);
    assert_eq!(forms[1].node.to_string(), r##"(fn* [%1] (#"%2" %1))"##);
}

#[test]
fn closed_pattern_validation_is_deferred_without_losing_type_or_raw_text() {
    for source in [r##"#"[""##, r##"#"(""##, r##"#"\q""##] {
        let form = read_all(0, source).unwrap().remove(0);
        assert_eq!(form.node.kind(), "regex");
        assert_eq!(form.node.to_string(), source);
    }
}

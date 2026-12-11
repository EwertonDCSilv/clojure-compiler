//! Unit tests for form_reader.rs.

use super::*;
use crate::{read_all, read_source};
use clojure_span::{line_col_of, LineCol};
use clojure_syntax::Form;

/// Reads every form of `reader` one at a time until end of input.
fn drain(mut reader: FormReader<'_>) -> Result<Vec<SForm>, Diagnostic> {
    let mut forms = Vec::new();
    while let Some(form) = reader.read_one()? {
        forms.push(form);
    }
    Ok(forms)
}

/// Prints forms with their byte ranges, so spans take part in comparisons.
fn printed(forms: &[SForm]) -> Vec<String> {
    forms
        .iter()
        .map(|f| format!("{}@{}..{}", f.node, f.span.start, f.span.end))
        .collect()
}

#[test]
fn sequential_reads_match_read_all() {
    let sources = [
        "",
        "(inc 1) :done",
        "(a)(b)[c]\"d\":e{:f 1}#{g}",
        "; head\n#_ skipped 'q @r #'s ^:m t",
        "#?(:clj 1 :cljs 2) #?(:cljs 3) 4 [#?@(:clj [5 6])]",
        "`(a ~b ~@c) #(+ % %2)",
    ];
    for source in sources {
        let incremental = drain(FormReader::new(3, source)).unwrap();
        let whole = read_all(3, source).unwrap();
        assert_eq!(printed(&incremental), printed(&whole), "{source:?}");
    }
}

#[test]
fn end_of_input_is_distinct_from_a_nil_form() {
    let mut reader = FormReader::new(0, "nil ; trailing\n");
    let first = reader.read_one().unwrap().expect("nil is a form");
    assert!(matches!(first.node, Form::Nil));
    assert!(reader.read_one().unwrap().is_none());
    assert!(reader.read_one().unwrap().is_none(), "end of input repeats");
    for source in [
        "",
        "   ",
        ";; only a comment",
        "#_ (dropped)",
        "#?(:cljs 1)",
    ] {
        assert!(
            FormReader::new(0, source).read_one().unwrap().is_none(),
            "{source:?}"
        );
    }
}

#[test]
fn cursor_stops_right_after_each_form() {
    let source = "(a)(b) [c]\n:d  sym ";
    let mut reader = FormReader::new(0, source);
    let mut offsets = Vec::new();
    while reader.read_one().unwrap().is_some() {
        offsets.push(reader.offset());
    }
    assert_eq!(offsets, [3, 6, 10, 13, 18]);
    assert_eq!(
        reader.offset(),
        source.len() as u32,
        "end of input consumes trivia"
    );
    assert_eq!(FormReader::new(0, "x").offset(), 0);
}

#[test]
fn input_ending_inside_a_form_is_an_error_not_end_of_input() {
    for (source, code) in [
        ("(a", "E0004"),
        ("[1 2] (", "E0004"),
        ("'", "E0033"),
        ("\"ab", "E0007"),
    ] {
        let error = drain(FormReader::new(0, source)).unwrap_err();
        assert_eq!(error.code, code, "{source:?}");
    }
}

#[test]
fn a_failed_reader_repeats_its_error() {
    let mut reader = FormReader::new(0, "1 (2 3");
    assert!(reader.read_one().unwrap().is_some());
    let first = reader.read_one().unwrap_err();
    let again = reader.read_one().unwrap_err();
    assert_eq!((first.code, first.span), (again.code, again.span));
}

#[test]
fn spans_keep_line_and_column_across_line_endings() {
    let source = "a\r\n  b\n\tc\rd";
    let forms = drain(FormReader::new(0, source)).unwrap();
    let starts: Vec<LineCol> = forms
        .iter()
        .map(|f| line_col_of(source, f.span.start))
        .collect();
    let expected = [(1, 1), (2, 3), (3, 2), (4, 1)].map(|(line, col)| LineCol { line, col });
    assert_eq!(starts, expected);
}

#[test]
fn source_mode_applies_namespace_declarations_between_reads() {
    let source = "(ns app.core (:require [clojure.string :as s])) ::s/k ::k";
    let initial = Resolver::new("user");
    let incremental = drain(FormReader::for_source(0, source, &initial)).unwrap();
    let whole = read_source(0, source, &initial).unwrap();
    assert_eq!(printed(&incremental), printed(&whole));
    assert_eq!(incremental[1].node.to_string(), ":clojure.string/k");
    assert_eq!(incremental[2].node.to_string(), ":app.core/k");
}

#[test]
fn explicit_context_resolves_auto_keywords() {
    let resolver = Resolver::new("app");
    let reader = FormReader::with_context(0, "::k", ReaderContext::Resolved(&resolver));
    assert_eq!(printed(&drain(reader).unwrap()), [":app/k@0..3"]);
}

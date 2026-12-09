//! Unit tests for lib.rs.

use super::*;

fn read1(text: &str) -> SForm {
    let forms = read_all(0, text).expect("deve ler");
    assert_eq!(forms.len(), 1, "esperava 1 form em {text:?}");
    forms.into_iter().next().unwrap()
}

fn dump(text: &str) -> String {
    read_all(0, text)
        .expect("deve ler")
        .iter()
        .map(|f| f.node.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn atoms() {
    assert_eq!(read1("42").node, Form::Int(42));
    assert_eq!(read1("-7").node, Form::Int(-7));
    assert_eq!(read1("2.5").node, Form::Float(2.5));
    assert_eq!(read1("nil").node, Form::Nil);
    assert_eq!(read1("true").node, Form::Bool(true));
    assert_eq!(read1("false").node, Form::Bool(false));
    assert_eq!(read1("foo").node, Form::sym("foo"));
    assert_eq!(read1(":kw").node, Form::kw("kw"));
    assert_eq!(read1("a/b").node, Form::Symbol(Name::qualified("a", "b")));
}

#[test]
fn strings_and_chars() {
    assert_eq!(read1(r#""hi\n""#).node, Form::Str("hi\n".into()));
    assert_eq!(read1(r#""A""#).node, Form::Str("A".into()));
    assert_eq!(read1(r"\newline").node, Form::Char('\n'));
    assert_eq!(read1(r"\a").node, Form::Char('a'));
    assert_eq!(read1(r"\A").node, Form::Char('A'));
}

#[test]
fn collections() {
    assert_eq!(dump("(1 2 3)"), "(1 2 3)");
    assert_eq!(dump("[1 2 3]"), "[1 2 3]");
    assert_eq!(dump("#{1 2}"), "#{1 2}");
    assert_eq!(dump("{:a 1 :b 2}"), "{:a 1, :b 2}");
    assert_eq!(dump("(a [b {:c 1}])"), "(a [b {:c 1}])");
}

#[test]
fn reader_macros_desugar() {
    assert_eq!(dump("'x"), "(quote x)");
    assert_eq!(dump("@x"), "(deref x)");
    assert_eq!(dump("#'x"), "(var x)");
    assert_eq!(dump("#(+ % 1)"), "(fn* [%1] (+ %1 1))");
    assert_eq!(dump("#(+ %1 %2)"), "(fn* [%1 %2] (+ %1 %2))");
}

#[test]
fn macro_boundaries_preserve_symbol_and_keyword_tokens() {
    for token in [
        "foo'bar", "message'", "foo#bar", "foo%bar", "%foo", "+foo'", "-foo#",
    ] {
        assert_eq!(read1(token).node, Form::sym(token), "{token}");
        assert_eq!(read1(&format!(":{token}")).node, Form::kw(token), "{token}");
    }
    assert_eq!(
        dump("'message' #'message'"),
        "(quote message')\n(var message')"
    );
}

#[test]
fn macro_boundaries_numbers_stop_at_nonterminating_symbol_macros() {
    for (source, expected) in [
        ("1'foo", "1\n(quote foo)"),
        ("1#_2", "1"),
        ("1%foo", "1\n%foo"),
        ("+1%foo", "1\n%foo"),
        ("-1#_2", "-1"),
        ("1%", "1\n%"),
        ("[1'foo 2#_3 4%foo]", "[1 (quote foo) 2 4 %foo]"),
    ] {
        assert_eq!(dump(source), expected, "{source}");
    }
}

#[test]
fn macro_boundaries_matrix_consumes_each_token_once() {
    // Every LispReader macro terminates numbers; quote, # and % stay in symbols.
    for macro_char in [
        '"', ';', '\'', '@', '^', '`', '~', '(', ')', '[', ']', '{', '}', '\\', '%', '#',
    ] {
        for prefix in ["name", "1", "+1", "-1"] {
            let source = format!("{prefix}{macro_char}tail");
            let mut reader = Reader::new(7, &source);
            let form = reader.read_form().unwrap();
            let symbolic = prefix == "name";
            let embedded = symbolic && matches!(macro_char, '\'' | '#' | '%');
            let end = if embedded { source.len() } else { prefix.len() } as u32;
            let expected = if symbolic {
                Form::sym(if embedded { &source } else { prefix })
            } else {
                Form::Int(if prefix == "-1" { -1 } else { 1 })
            };
            assert_eq!(form.node, expected, "{source}");
            assert_eq!(form.span, Span::new(7, 0, end), "{source}");
            assert_eq!(reader.offset(), end, "{source}");
            assert_eq!(
                reader.peek(),
                if embedded { None } else { Some(macro_char) }
            );
        }
    }
    assert_eq!(read1("foo:bar").node, Form::sym("foo:bar"));
    for source in ["1foo", "1:foo", "+1foo", "-1foo"] {
        let error = read_all(7, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0022", "{source}");
        assert_eq!(error.span, Some(Span::new(7, 0, source.len() as u32)));
    }
}

#[test]
fn macro_boundaries_preserve_utf8_spans_and_eof_errors() {
    let source = "ação' 1%fim";
    let forms = read_all(9, source).unwrap();
    assert_eq!(forms.len(), 3);
    assert_eq!(forms[0].node, Form::sym("ação'"));
    assert_eq!(forms[0].span, Span::new(9, 0, 7));
    assert_eq!(forms[1].span, Span::new(9, 8, 9));
    assert_eq!(forms[2].span, Span::new(9, 9, 13));
    for (source, code, start) in [("1'", "E0002", 2), ("1#", "E0014", 1)] {
        let error = read_all(9, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, code, "{source}");
        assert_eq!(error.span, Some(Span::new(9, start, 2)));
    }
}

#[test]
fn discard_and_comments() {
    assert_eq!(dump("1 #_2 3"), "1\n3");
    assert_eq!(dump("; comment\n42"), "42");
    assert_eq!(dump("[1 #_2 3]"), "[1 3]");
}

#[test]
fn metadata() {
    assert_eq!(dump("^:private x"), "^:private x");
    assert_eq!(dump("^{:a 1} x"), "^{:a 1} x");
}

#[test]
fn errors_have_spans() {
    let e = read_all(0, "(1 2").unwrap_err();
    assert!(e.has_errors());
    assert_eq!(e.items[0].code, "E0004");
    assert!(e.items[0].span.is_some());
}

#[test]
fn unsupported_are_diagnosed() {
    assert_eq!(read_all(0, "1/2").unwrap_err().items[0].code, "E0020");
    assert_eq!(read_all(0, "42N").unwrap_err().items[0].code, "E0021");
    assert_eq!(dump("`x"), "(quote x)");
}

#[test]
fn shebang_commas_unicode_and_nested_discard_are_trivia_safe() {
    assert_eq!(dump("#!/usr/bin/env clojure\n[1, 2 #_#_3 4 5]"), "[1 2 5]");
    assert_eq!(read1(r#""olá \u03b2""#).node, Form::Str("olá β".into()));
}

#[test]
fn named_and_unicode_characters() {
    assert_eq!(read1(r"\tab").node, Form::Char('\t'));
    assert_eq!(read1(r"\space").node, Form::Char(' '));
    assert_eq!(read1(r"\return").node, Form::Char('\r'));
    assert_eq!(read1(r"\backspace").node, Form::Char('\u{8}'));
    assert_eq!(read1(r"\formfeed").node, Form::Char('\u{c}'));
    assert_eq!(read1(r"\u03b2").node, Form::Char('β'));
}

#[test]
fn octal_characters_read_one_to_three_digits_up_to_377() {
    let cases = [
        (r"\o101", 'A'),
        (r"\o60", '0'),
        (r"\o0", '\0'),
        (r"\o000", '\0'),
        (r"\o7", '\u{7}'),
        (r"\o377", '\u{ff}'),
        // A lone `o` is the character itself, not an empty octal escape.
        (r"\o", 'o'),
    ];
    for (source, expected) in cases {
        assert_eq!(read1(source).node, Form::Char(expected), "{source:?}");
    }
    // The delimiter after the digits belongs to the enclosing form.
    assert_eq!(read1(r"[\o101]").node.to_string(), r"[\A]");
}

#[test]
fn invalid_octal_characters_report_e0016_over_the_whole_token() {
    let cases = [
        (r"\o400", "[0, 377]"),
        (r"\o1234", "4 dígitos"),
        (r"\o8", "`8`"),
        (r"\o12a", "`a`"),
        (r"\oops", "`o`"),
    ];
    for (source, fragment) in cases {
        let error = read_all(3, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0016", "{source:?}");
        let end = u32::try_from(source.len()).unwrap();
        assert_eq!(error.span, Some(Span::new(3, 0, end)), "{source:?}");
        assert!(
            error.message.contains(fragment),
            "{source:?}: {}",
            error.message
        );
    }
}

#[test]
fn legacy_metadata_reads_like_caret_metadata() {
    let cases = [
        ("#^String x", "^String x"),
        ("#^{:a 1} x", "^{:a 1} x"),
        ("#^:private x", "^:private x"),
        ("#^\"doc\" x", "^\"doc\" x"),
        ("#^[long] f", "^[long] f"),
        // Chaining, mixed forms, whitespace, and nesting inside collections.
        ("#^:a #^:b x", "^:a ^:b x"),
        ("#^:a ^:b x", "^:a ^:b x"),
        ("#^ String \n x", "^String x"),
        ("[#^String x]", "[^String x]"),
    ];
    for (legacy, caret) in cases {
        assert_eq!(dump(legacy), dump(caret), "{legacy:?}");
    }
    // The form's span starts at `#`.
    assert_eq!(read1("#^:a x").span, Span::new(0, 0, 6));
}

#[test]
fn legacy_metadata_errors_match_caret_metadata() {
    // A missing metadata value or target fails where the next form should start.
    let cases = [
        ("#^", "E0002", 2..2),
        ("#^:a", "E0002", 4..4),
        ("[#^:a]", "E0003", 5..6),
    ];
    for (source, code, range) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        let caret = read_all(0, &source.replacen("#^", "^", 1))
            .unwrap_err()
            .items
            .remove(0);
        assert_eq!(error.code, caret.code, "{source:?}");
        assert_eq!(error.code, code, "{source:?}");
        let span = Span::new(0, range.start, range.end);
        assert_eq!(error.span, Some(span), "{source:?}");
    }
}

#[test]
fn symbolic_values_read_as_floats() {
    assert_eq!(read1("##Inf").node, Form::Float(f64::INFINITY));
    assert_eq!(read1("##-Inf").node, Form::Float(f64::NEG_INFINITY));
    assert!(matches!(read1("##NaN").node, Form::Float(x) if x.is_nan()));
    assert_eq!(read1("##-Inf").span, Span::new(0, 0, 6));
    // `##` reads one complete form, so trivia and metadata may precede the name.
    assert_eq!(read1("## Inf").node, Form::Float(f64::INFINITY));
    assert_eq!(read1("##^:a Inf").node, Form::Float(f64::INFINITY));
    assert_eq!(dump("[##Inf ##-Inf ##NaN]"), "[##Inf ##-Inf ##NaN]");
    assert_eq!(dump("`(f ##Inf)"), dump("`(f ~##Inf)"));
}

#[test]
fn unknown_symbolic_values_report_e0030() {
    let cases = [
        ("##inf", 0..5, "valor simbólico desconhecido `##inf`"),
        ("##Bogus", 0..7, "valor simbólico desconhecido `##Bogus`"),
        (
            "##foo/Inf",
            0..9,
            "valor simbólico desconhecido `##foo/Inf`",
        ),
        ("##Inf1", 0..6, "valor simbólico desconhecido `##Inf1`"),
        ("##1", 0..3, "token inválido `##1`"),
        ("[##[]]", 1..5, "token inválido `##[]`"),
    ];
    for (source, range, message) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0030", "{source:?}");
        let span = Span::new(0, range.start, range.end);
        assert_eq!(error.span, Some(span), "{source:?}");
        assert_eq!(error.message, message, "{source:?}");
    }
    // Without a following form, the usual end-of-file error applies.
    let error = read_all(0, "##").unwrap_err().items.remove(0);
    assert_eq!(error.code, "E0002");
}

#[test]
fn structural_errors_have_stable_codes() {
    let cases = [
        (")", "E0003"),
        ("[1 2", "E0004"),
        ("[1}", "E0005"),
        ("{:a 1 :b}", "E0006"),
        ("\"open", "E0007"),
        (r#""\u12x4""#, "E0008"),
        (r#""\q""#, "E0009"),
        ("`~@x", "E0026"),
        ("#\"x", "E0028"),
        ("#?x", "E0013"),
        ("#z", "E0014"),
        ("\\", "E0015"),
        (r"\unknown", "E0016"),
        ("::auto", "E0023"),
        (":", "E0018"),
    ];
    for (source, code) in cases {
        assert_eq!(
            read_all(0, source).unwrap_err().items[0].code,
            code,
            "{source:?}"
        );
    }
}

#[test]
fn unreadable_form_is_rejected_at_its_prefix() {
    // The printed object after `#<` is never read: the span covers only `#<`.
    let cases = [
        ("#<", 0),
        ("#<java.lang.Object@1f>", 0),
        ("#<unterminated", 0),
        ("[1 #<Atom 1> 2]", 3),
        ("(f #<)", 3),
        ("{:a #<x>}", 4),
    ];
    for (source, start) in cases {
        let error = read_all(5, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0029", "{source:?}");
        assert_eq!(
            error.span,
            Some(Span::new(5, start, start + 2)),
            "{source:?}"
        );
        assert!(
            error.message.contains("#<"),
            "{source:?}: {}",
            error.message
        );
    }
}

#[test]
fn unreadable_form_is_not_hidden_by_discard() {
    // Like the JVM reader, `#_` reads the discarded form, so `#<` still fails.
    let error = read_all(0, "#_ #<x> 1").unwrap_err().items.remove(0);
    assert_eq!(error.code, "E0029");
    assert_eq!(error.span, Some(Span::new(0, 3, 5)));
}

#[test]
fn anonymous_function_tracks_positional_and_rest_arguments() {
    assert_eq!(
        dump("#(list % %3 %& {:value %})"),
        "(fn* [%1 %2 %3 & %&] (list %1 %3 %& {:value %1}))"
    );
}

#[test]
fn qualified_keywords_and_numeric_forms() {
    assert_eq!(
        read1(":algo/name").node,
        Form::Keyword(Name::qualified("algo", "name"))
    );
    assert_eq!(read1("+12").node, Form::Int(12));
    assert_eq!(read1("-2.5e2").node, Form::Float(-250.0));
    assert_eq!(read1("/").node, Form::sym("/"));
    assert_eq!(read_all(0, "12oops").unwrap_err().items[0].code, "E0022");
}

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
    assert_eq!(dump("@x"), "(clojure.core/deref x)");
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
    // A prefix at the end of the source is E0033 over the prefix (#77, #86).
    for (source, code, start) in [("1'", "E0033", 1), ("1#", "E0033", 1)] {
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
fn metadata_quote_unquote_and_symbolic_prefixes_at_end_of_file_report_e0033() {
    // (source, quoted prefix, span start, span end): the span covers the
    // prefix, and for metadata also the metadata already read.
    let cases = [
        ("^", "^", 0, 1),
        ("^:m", "^", 0, 3),
        ("x ^{:a 1} ; c", "^", 2, 9),
        ("^ #_ :m", "^", 0, 1),
        ("`", "`", 0, 1),
        ("` #_ 1", "`", 0, 1),
        ("~", "~", 0, 1),
        ("[1 ~@", "~@", 3, 5),
        ("##", "##", 0, 2),
        ("## ;c", "##", 0, 2),
    ];
    for (source, syntax, start, end) in cases {
        let error = read_all(2, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0033", "{source:?}");
        assert!(
            error.message.starts_with(&format!("`{syntax}` sem form")),
            "{source:?}: {}",
            error.message
        );
        assert_eq!(error.span, Some(Span::new(2, start, end)), "{source:?}");
    }
}

#[test]
fn arbitrary_precision_suffixes_follow_the_clojure_number_grammar() {
    // `N` only follows an integer and `M` follows an integer or a float
    // (#14, #15); anything else is E0022.
    let cases = [
        ("1E1N", "E0022"),
        ("1.5N", "E0022"),
        ("1.N", "E0022"),
        ("1e1.5M", "E0022"),
        ("1.5MM", "E0022"),
    ];
    for (source, code) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, code, "{source:?}");
        assert_eq!(
            error.span,
            Some(Span::new(0, 0, source.len() as u32)),
            "{source:?}"
        );
    }
}

/// Builds a string literal source, writing each `|` as a backslash so the
/// escapes stay readable.
fn string_source(body: &str) -> String {
    format!("\"{}\"", body.replace('|', "\\"))
}

#[test]
fn string_escapes_follow_the_clojure_string_reader() {
    let cases: [(&str, &str); 15] = [
        ("|b|f", "\u{8}\u{c}"),
        ("|0", "\0"),
        ("|7", "\u{7}"),
        ("|07", "\u{7}"),
        ("|101", "A"),
        ("|377", "\u{ff}"),
        ("|1234", "S4"),
        ("|3777", "\u{ff}7"),
        ("|0 x", "\0 x"),
        ("|12(", "\n("),
        ("|1,", "\u{1},"),
        ("|uD83D|uDE00", "\u{1f600}"),
        ("|u12345", "\u{1234}5"),
        ("|u0000", "\0"),
        ("|n|t|r|||\"", "\n\t\r\\\""),
    ];
    for (body, text) in cases {
        let source = string_source(body);
        assert_eq!(read1(&source).node, Form::Str(text.into()), "{source}");
    }
}

#[test]
fn invalid_string_escapes_report_the_escape_span() {
    // (body, code, span start, span end): spans run from the backslash
    // through the character that made the escape invalid.
    let cases = [
        ("|400", "E0009", 1, 5),
        ("|8", "E0009", 1, 3),
        ("|0a", "E0009", 1, 4),
        ("|a", "E0009", 1, 3),
        ("x|u004", "E0008", 2, 7),
        ("|u004G", "E0008", 1, 7),
        ("|uZZZZ", "E0008", 1, 4),
        ("|uD83D", "E0008", 1, 7),
        ("|uDE00x", "E0008", 1, 7),
        ("|uD83Dx", "E0008", 1, 7),
        ("|uD83D|uD83D", "E0008", 1, 7),
    ];
    for (body, code, start, end) in cases {
        let source = string_source(body);
        let error = read_all(0, &source).unwrap_err().items.remove(0);
        assert_eq!(error.code, code, "{source}");
        assert_eq!(error.span, Some(Span::new(0, start, end)), "{source}");
    }
}

#[test]
fn character_literals_consume_the_whole_token() {
    // As in CharacterReader, the token after `\\` runs to whitespace or a
    // terminating macro, so `'`, `#`, and `%` stay inside it.
    for source in [
        "\\00", "\\12", "\\0009", "\\(x", "\\a#", "\\a%", "\\a'", "\\nul",
    ] {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0016", "{source:?}");
        assert_eq!(
            error.span,
            Some(Span::new(0, 0, source.len() as u32)),
            "{source:?}"
        );
    }
    assert_eq!(dump("\\a;c"), "\\a");
    assert_eq!(dump("\\a@b"), "\\a\n(clojure.core/deref b)");
    assert_eq!(dump("[\\( \\, \\ ]"), "[\\( \\, \\space]");
}

#[test]
fn supplementary_and_surrogate_characters_are_not_clojure_chars() {
    let bmp_limit = read1("\\\u{ffff}");
    assert_eq!(bmp_limit.node, Form::Char('\u{ffff}'));
    for source in ["\\\u{1f600}", "\\u12345", "\\u004"] {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0016", "{source:?}");
        assert_eq!(
            error.span,
            Some(Span::new(0, 0, source.len() as u32)),
            "{source:?}"
        );
    }
}

#[test]
fn discard_at_end_of_file_reports_e0033_at_the_discard() {
    for (source, start) in [("#_", 0), ("1 #_", 2), ("#_ #_ 1", 0), ("[1] #_ ; c\n", 4)] {
        let error = read_all(3, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0033", "{source:?}");
        assert_eq!(
            error.span,
            Some(Span::new(3, start, start + 2)),
            "{source:?}"
        );
    }
}

#[test]
fn discarded_placeholders_still_set_the_anonymous_function_arity() {
    assert_eq!(dump("#(+ 1 #_ %)"), "(fn* [%1] (+ 1))");
    assert_eq!(dump("#(+ % #_ %2)"), "(fn* [%1 %2] (+ %1))");
    assert_eq!(dump("#(list #_ %&)"), "(fn* [& %&] (list))");
    assert_eq!(
        dump("#(list #_ #_ %3 [%&])"),
        "(fn* [%1 %2 %3 & %&] (list))"
    );
    // A discard outside `#()` never leaks placeholders into a later function.
    assert_eq!(dump("#_ %3 #(list %)"), "(fn* [%1] (list %1))");
}

#[test]
fn metadata() {
    assert_eq!(dump("^:private x"), "^{:private true} x");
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
fn radix_integers_read_as_i64_values() {
    assert_eq!(
        dump("0x2a 0XFF 052 2r101010 36rZ 36rZN -0x8000000000000000 [00 +8r777]"),
        "42\n255\n42\n42\n35\n1283\n-9223372036854775808\n[0 511]"
    );
    let Form::Vector(items) = read1("[1 0x2a]").node else {
        panic!("expected a vector");
    };
    assert_eq!(items[1].span, Span::new(0, 3, 7));
}

#[test]
fn invalid_radix_integers_report_over_the_whole_token() {
    // (source, code, start, end): a leading zero before 8 or 9, a radix
    // outside 2..=36 and a digit outside the radix are errors over the whole
    // token.
    let cases = [
        ("[1 08]", "E0022", 3, 5),
        ("37r1", "E0022", 0, 4),
        ("2r123", "E0022", 0, 5),
    ];
    for (source, code, start, end) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, code, "{source}");
        assert_eq!(error.span, Some(Span::new(0, start, end)), "{source}");
    }
}

#[test]
fn prefix_reader_macros_wrap_exactly_one_form() {
    let cases = [
        ("@@x", "(clojure.core/deref (clojure.core/deref x))"),
        ("@ ;c\n x", "(clojure.core/deref x)"),
        ("'#_ x y", "(quote y)"),
        ("''x", "(quote (quote x))"),
        ("@#'x", "(clojure.core/deref (var x))"),
        ("'@x", "(quote (clojure.core/deref x))"),
        ("#' x", "(var x)"),
        ("#'a/b", "(var a/b)"),
        ("[@x 1]", "[(clojure.core/deref x) 1]"),
    ];
    for (source, printed) in cases {
        assert_eq!(dump(source), printed, "{source:?}");
    }
}

#[test]
fn prefix_reader_macros_at_end_of_file_report_e0033_at_the_prefix() {
    // (source, prefix start, prefix end): trivia and discarded forms after
    // the prefix do not count as the wrapped form.
    let cases = [
        ("'", 0, 1),
        ("@", 0, 1),
        ("#'", 0, 2),
        ("' ", 0, 1),
        ("#'\n", 0, 2),
        ("@ ;c", 0, 1),
        ("'#_ x", 0, 1),
        ("[1 @", 3, 4),
    ];
    for (source, start, end) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0033", "{source:?}");
        assert_eq!(error.span, Some(Span::new(0, start, end)), "{source:?}");
    }
    let unmatched = read_all(0, "(')").unwrap_err().items.remove(0);
    assert_eq!(unmatched.code, "E0003");
}

#[test]
fn bigint_literals_read_as_exact_constructor_forms() {
    for (source, printed) in [
        ("42N", "42N"),
        ("-0N", "0N"),
        ("0x1FN", "31N"),
        ("9223372036854775808", "9223372036854775808N"),
        ("-0x8000000000000001", "-9223372036854775809N"),
        ("[1 2N]", "[1 2N]"),
    ] {
        assert_eq!(dump(source), printed, "{source}");
    }
    let form = read1("  12N");
    assert_eq!(form.span, Span::new(0, 2, 5));
    let Form::List(items) = &form.node else {
        panic!("expected the constructor call");
    };
    assert!(items.iter().all(|item| item.span == form.span));
    assert_eq!(dump("`[1N ~x]"), dump("(clojure.core/apply clojure.core/vector (clojure.core/seq (clojure.core/concat (clojure.core/list (quote 1N)) (clojure.core/list x))))"));
}

#[test]
fn ratio_literals_read_as_exact_constructor_forms() {
    for (source, printed) in [
        ("22/7", "22/7"),
        ("-04/2", "-4/2"),
        ("+1/3", "1/3"),
        ("[1 2/3]", "[1 2/3]"),
    ] {
        assert_eq!(dump(source), printed, "{source}");
    }
    let form = read1(" 1/2");
    assert_eq!(form.span, Span::new(0, 1, 4));
}

#[test]
fn bigdecimal_literals_read_as_exact_constructor_forms() {
    for (source, printed) in [
        ("3.14M", "3.14M"),
        ("+1e3M", "1e3M"),
        ("-0.0M", "-0.0M"),
        ("7M", "7M"),
        ("[1.M]", "[1.M]"),
    ] {
        assert_eq!(dump(source), printed, "{source}");
    }
    assert_eq!(read1(" 2M").span, Span::new(0, 1, 3));
}

#[test]
fn unsupported_are_diagnosed() {
    assert_eq!(read_all(0, "1/0").unwrap_err().items[0].code, "E0020");
    assert_eq!(read_all(0, "1/2N").unwrap_err().items[0].code, "E0022");
    assert_eq!(dump("`x"), "(quote x)");
}

#[test]
fn shebang_commas_unicode_and_nested_discard_are_trivia_safe() {
    assert_eq!(dump("#!/usr/bin/env clojure\n[1, 2 #_#_3 4 5]"), "[1 2 5]");
    assert_eq!(read1(r#""olá \u03b2""#).node, Form::Str("olá β".into()));
}

#[test]
fn line_comments_end_at_cr_lf_crlf_or_eof_in_every_collection() {
    assert_eq!(dump("1; c\r2"), "1\n2");
    assert_eq!(dump("1; c\r\n2"), "1\n2");
    assert_eq!(dump("#!sh\r3"), "3");
    assert_eq!(dump("1;eof"), "1");
    assert_eq!(dump("(1 ;c\r2)"), "(1 2)");
    assert_eq!(dump("[1 ;c\n 2]"), "[1 2]");
    assert_eq!(dump("{:a ;c\r\n 1}"), "{:a 1}");
    assert_eq!(dump("#{1 ;c\r 2}"), "#{1 2}");
}

#[test]
fn whitespace_follows_the_java_character_is_whitespace_domain() {
    // Separators on the JVM, including the information separators U+001C..U+001F.
    for separator in [
        '\u{1c}', '\u{1f}', '\u{1680}', '\u{2006}', '\u{2028}', '\u{3000}',
    ] {
        assert_eq!(dump(&format!("1{separator}2")), "1\n2", "{separator:?}");
    }
    // Non-breaking spaces, NEL and the byte order mark are token constituents.
    for constituent in ['\u{a0}', '\u{85}', '\u{2007}', '\u{202f}', '\u{feff}'] {
        let source = format!("a{constituent}b");
        assert_eq!(read1(&source).node, Form::sym(&source), "{constituent:?}");
    }
}

#[test]
fn trivia_keeps_the_spans_of_adjacent_forms() {
    let forms = read_all(4, "\u{3000}a ;c\r\u{1c}bb").expect("deve ler");
    let spans: Vec<_> = forms.iter().map(|form| form.span).collect();
    assert_eq!(spans, [Span::new(4, 3, 4), Span::new(4, 9, 11)]);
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
    // A missing metadata value or target at the end of the source is E0033
    // over the prefix and any metadata already read; a closing delimiter is
    // E0003 where the next form should start.
    let cases = [
        ("#^", "E0033", 0..2),
        ("#^:a", "E0033", 0..4),
        ("[#^:a]", "E0003", 5..6),
    ];
    for (source, code, range) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        let caret = read_all(0, &source.replacen("#^", "^", 1))
            .unwrap_err()
            .items
            .remove(0);
        assert_eq!(error.code, caret.code, "{source:?}");
        if code == "E0033" {
            assert!(error.message.starts_with("`#^` sem form"), "{source:?}");
        }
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
    // Without a following form, the end of the source is E0033 over `##`.
    let error = read_all(0, "##").unwrap_err().items.remove(0);
    assert_eq!(error.code, "E0033");
    assert_eq!(error.span, Some(Span::new(0, 0, 2)));
}

#[test]
fn duplicate_map_keys_and_set_elements_report_e0031() {
    // (source, span of the second occurrence, message, location of the first)
    let cases = [
        (
            "{:a 1 :a 2}",
            6..8,
            "chave duplicada no mapa: `:a`",
            "linha 1, coluna 2",
        ),
        (
            "#{1 2 1}",
            6..7,
            "elemento duplicado no set: `1`",
            "linha 1, coluna 3",
        ),
        (
            "{[1 2] :v (1 2) :w}",
            10..15,
            "chave duplicada no mapa: `(1 2)`",
            "linha 1, coluna 2",
        ),
        (
            "#{#{1 2} #{2 1}}",
            9..15,
            "elemento duplicado no set: `#{2 1}`",
            "linha 1, coluna 3",
        ),
        (
            "{0.0 :z -0.0 :n}",
            8..12,
            "chave duplicada no mapa: `-0.0`",
            "linha 1, coluna 2",
        ),
        (
            "{^:m x 1 x 2}",
            9..10,
            "chave duplicada no mapa: `x`",
            "linha 1, coluna 2",
        ),
        (
            "#{##NaN ##NaN}",
            8..13,
            "elemento duplicado no set: `##NaN`",
            "linha 1, coluna 3",
        ),
        (
            "{'a 1 'a 2}",
            6..8,
            "chave duplicada no mapa: `(quote a)`",
            "linha 1, coluna 2",
        ),
        (
            "{[] 1 () 2}",
            6..8,
            "chave duplicada no mapa: `()`",
            "linha 1, coluna 2",
        ),
        (
            "{:x 0\n  nil 1\n  nil 2}",
            16..19,
            "chave duplicada no mapa: `nil`",
            "linha 2, coluna 3",
        ),
    ];
    for (source, range, message, first) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0031", "{source:?}");
        assert_eq!(error.message, message, "{source:?}");
        let span = Span::new(0, range.start, range.end);
        assert_eq!(error.span, Some(span), "{source:?}");
        let note = format!("primeira ocorrência na {first}");
        assert_eq!(error.notes, vec![note], "{source:?}");
    }
}

#[test]
fn duplicates_are_found_in_large_and_nested_literals() {
    let large = "{:a 1 :b 2 :c 3 :d 4 :e 5 :f 6 :g 7 :h 8 :i 9 :a 10}";
    let error = read_all(0, large).unwrap_err().items.remove(0);
    assert_eq!(error.code, "E0031");
    assert_eq!(error.span, Some(Span::new(0, 46, 48)));
    // The inner literal fails on its own, before the outer one is complete.
    let error = read_all(0, "[{:k #{1 1}}]").unwrap_err().items.remove(0);
    assert_eq!(error.message, "elemento duplicado no set: `1`");
}

#[test]
fn distinct_literal_entries_are_accepted() {
    let sources = [
        "{1 :a 1.0 :b}",
        "#{x y}",
        "#{a \"a\" \\a :a}",
        "#{#\"a\" #\"a\"}",
        "{(f) 1 (g) 2}",
        "#{[1 2] [2 1] #{1} {1 2}}",
        "{:a 1 :user/a 2}",
        "#{##Inf ##-Inf ##NaN 0.0}",
        "{[] 1 #{} 2 {} 3}",
    ];
    for source in sources {
        assert!(read_all(0, source).is_ok(), "{source:?}");
    }
}

#[test]
fn reader_eval_is_rejected_before_its_form_is_read() {
    // (source, offset of `#=`): the form after `#=` is never read, so even an
    // unterminated one reports E0032 rather than a delimiter error.
    let cases = [
        ("#=", 0),
        ("#=(+ 1 2)", 0),
        ("#=(java.lang.System/exit 1)", 0),
        ("#=unterminated (", 0),
        ("[1 #=(f) 2]", 3),
        ("{:a #=x}", 4),
        ("#_ #=(f) 1", 3),
        ("`(a #=(b))", 4),
    ];
    for (source, start) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        assert_eq!(error.code, "E0032", "{source:?}");
        let span = Span::new(0, start, start + 2);
        assert_eq!(error.span, Some(span), "{source:?}");
        assert!(error.message.contains("`#=`"), "{source:?}");
    }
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
        ("#?x", "E0041"),
        ("#1 2", "E0014"),
        ("#z 1", "E0034"),
        ("#a/b.C [1]", "E0035"),
        ("#a.B (1)", "E0043"),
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

#[test]
fn collection_diagnostics_name_the_complete_opener() {
    // (source, code, quoted opener, span start, span end)
    let cases = [
        ("(1 (2)", "E0004", "`(`", 0, 6),
        ("[1 2", "E0004", "`[`", 0, 4),
        ("{:a 1", "E0004", "`{`", 0, 5),
        ("#{1", "E0004", "`#{`", 0, 3),
        ("#(1", "E0004", "`#(`", 0, 3),
        ("[1)", "E0005", "`[`", 0, 3),
        ("{:a [1 2}", "E0005", "`[`", 4, 9),
        ("#{1)", "E0005", "`#{`", 0, 4),
        ("#(f]", "E0005", "`#(`", 0, 4),
    ];
    for (source, code, opener, start, end) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        let span = error.span.expect("collection diagnostics carry a span");
        assert_eq!(
            (error.code, span.start, span.end),
            (code, start, end),
            "{source:?}"
        );
        assert!(
            error.message.contains(opener),
            "{source:?}: {}",
            error.message
        );
    }
}

#[test]
fn a_collection_reads_nothing_past_its_closing_delimiter() {
    let forms = read_all(0, "[1]2(a)b{}#{}[[]]:k").unwrap();
    let printed: Vec<String> = forms.iter().map(|form| form.node.to_string()).collect();
    assert_eq!(printed, ["[1]", "2", "(a)", "b", "{}", "#{}", "[[]]", ":k"]);
    let error = read_all(0, "[1]]").unwrap_err().items.remove(0);
    let span = error.span.expect("E0003 carries a span");
    assert_eq!((error.code, span.start, span.end), ("E0003", 3, 4));
}

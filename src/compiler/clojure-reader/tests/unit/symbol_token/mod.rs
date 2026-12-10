//! Unit tests for symbol_token.rs.

use super::*;
use crate::read_all;

/// Formats an optional name as `ns|name`, or `-` for an invalid token.
fn shown(name: Option<Name>) -> String {
    name.map_or_else(
        || "-".to_string(),
        |name| format!("{}|{}", name.ns.unwrap_or_default(), name.name),
    )
}

#[test]
fn symbols_follow_the_clojure_symbol_pattern() {
    // Expected results come from `read-string` in Clojure 1.12.5.
    let cases = [
        ("a", "|a"),
        ("a/b", "a|b"),
        ("a/b/c", "a|b/c"),
        ("a//", "a|/"),
        ("a//b", "a|/b"),
        ("a:b", "|a:b"),
        ("+a", "|+a"),
        ("-a/b", "-a|b"),
        (".a", "|.a"),
        ("a.", "|a."),
        ("a/.b", "a|.b"),
        ("é/ü", "é|ü"),
        ("a/١", "a|١"),
        ("a#b", "|a#b"),
        ("a'b", "|a'b"),
        ("%1", "|%1"),
        ("a/:b", "a|:b"),
        ("a/b:c", "a|b:c"),
        ("nil/a", "nil|a"),
        ("a%/b", "a%|b"),
        ("a/%", "a|%"),
    ];
    for (token, expected) in cases {
        assert_eq!(shown(symbol_name(token)), expected, "{token:?}");
    }
}

#[test]
fn array_class_symbols_split_at_the_last_slash() {
    let cases = [
        ("a/1", "a|1"),
        ("a/9", "a|9"),
        ("a.b/2", "a.b|2"),
        ("a/b/1", "a/b|1"),
        ("a//1", "a/|1"),
        ("a:/1", "a:|1"),
        ("a:b/1", "a:b|1"),
        ("é/1", "é|1"),
    ];
    for (token, expected) in cases {
        assert_eq!(shown(symbol_name(token)), expected, "{token:?}");
    }
}

#[test]
fn invalid_symbol_tokens_are_rejected() {
    let tokens = [
        "a/", "/a", "a:", "a::b", "//", "a:/b", "a:/", "a/b:", "true:", "a/12", "a/0", "/1",
        "a/1a", "a/b/",
    ];
    for token in tokens {
        assert_eq!(shown(symbol_name(token)), "-", "{token:?}");
    }
}

#[test]
fn keywords_follow_the_same_pattern_with_their_colon() {
    let cases = [
        ("a", "|a"),
        ("/", "|/"),
        ("1", "|1"),
        ("true", "|true"),
        ("a/b/c", "a|b/c"),
        ("a//", "a|/"),
        ("a/:b", "a|:b"),
        ("a/", "-"),
        ("/a", "-"),
        ("a:", "-"),
        ("a::b", "-"),
        ("a/1", "-"),
    ];
    for (token, expected) in cases {
        assert_eq!(shown(keyword_name(token)), expected, "{token:?}");
    }
}

#[test]
fn invalid_tokens_report_e0036_over_the_whole_token() {
    let cases = [
        ("a/", 0, 2),
        ("[x /a]", 3, 5),
        ("(f a::b)", 3, 7),
        (":a/", 0, 3),
        ("{:k :a:}", 4, 7),
        ("a/12", 0, 4),
    ];
    for (source, start, end) in cases {
        let error = read_all(0, source).unwrap_err().items.remove(0);
        let span = error.span.expect("reader diagnostics carry a span");
        assert_eq!(
            (error.code, span.start, span.end),
            ("E0036", start, end),
            "{source:?}"
        );
        assert!(
            error.message.contains("token inválido"),
            "{}",
            error.message
        );
    }
}

#[test]
fn reserved_words_and_slash_keep_their_meaning() {
    let forms = read_all(0, "nil true false / :/ a/nil").unwrap();
    let printed: Vec<String> = forms.iter().map(|form| form.node.to_string()).collect();
    assert_eq!(printed, ["nil", "true", "false", "/", ":/", "a/nil"]);
}

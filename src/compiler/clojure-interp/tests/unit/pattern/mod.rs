//! Unit tests of the build-time regex parser (#429), declared by `pattern.rs`.

use super::parse::{ClassItem, Node, Parser, Perl};
use super::Pattern;

fn parse(source: &str) -> Result<Node, String> {
    Parser::new(source).parse()
}

#[test]
fn groups_are_numbered_in_source_order_and_non_capturing_groups_are_not() {
    let mut parser = Parser::new("(a)(?:b)(c(d))");
    parser.parse().expect("valid pattern");
    assert_eq!(parser.groups, 3);
}

#[test]
fn quantifiers_record_bounds_and_laziness() {
    let Node::Concat(items) = parse("a{2,}?").expect("valid") else {
        panic!("sequence expected");
    };
    assert_eq!(
        items,
        vec![Node::Repeat {
            node: Box::new(Node::Char('a')),
            min: 2,
            max: None,
            greedy: false
        }]
    );
}

#[test]
fn classes_keep_ranges_perl_items_and_a_trailing_dash() {
    let Node::Concat(items) = parse(r"[^a-c\d-]").expect("valid") else {
        panic!("sequence expected");
    };
    assert_eq!(
        items,
        vec![Node::Class {
            negated: true,
            items: vec![
                ClassItem::Range('a', 'c'),
                ClassItem::Perl(Perl::Digit, false),
                ClassItem::Range('-', '-'),
            ],
            fold: false,
        }]
    );
}

#[test]
fn constructs_outside_the_subset_name_what_is_unsupported() {
    for (source, construct) in [
        ("(?=a)", "lookaround"),
        ("(?!a)", "lookaround"),
        ("(?<=a)b", "lookaround"),
        ("(?<!a)b", "lookaround"),
        ("(?<n>a)", "grupos nomeados"),
        ("(?>a)", "atômicos"),
        ("(?u)a", "modificador"),
        ("a++", "possessivos"),
        (r"\1", "escape"),
        (r"[\Qa\E]", "escape"),
        ("[a[b]]", "aninhadas"),
        ("[a&&b]", "interseção"),
    ] {
        let error = parse(source).expect_err(source);
        assert!(
            error.contains("não suporta") && error.contains(construct),
            "{source}: {error}"
        );
    }
}

#[test]
fn malformed_patterns_are_invalid() {
    for source in ["(a", "a)", "*a", "[b-a]", "a{3,1}", "[]", "(?q)a", "(?i"] {
        let error = parse(source).expect_err(source);
        assert!(error.starts_with("regex inválida"), "{source}: {error}");
    }
}

/// The text of the leftmost match of `source` in `text`.
fn found(source: &str, text: &str) -> Option<String> {
    let pattern = Pattern::compile(source).expect(source);
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = pattern.find(&chars, 0)?[0]?;
    Some(chars[start..end].iter().collect())
}

/// The texts of every successive match of `source` in `text`.
fn every(source: &str, text: &str) -> Vec<String> {
    let pattern = Pattern::compile(source).expect(source);
    let chars: Vec<char> = text.chars().collect();
    pattern
        .find_all(&chars)
        .into_iter()
        .filter_map(|caps| caps[0])
        .map(|(start, end)| chars[start..end].iter().collect())
        .collect()
}

#[test]
fn input_anchors_follow_java_line_rules() {
    assert_eq!(found(r"\Aab", "ab").as_deref(), Some("ab"));
    assert_eq!(found(r"\Ab", "ab"), None);
    assert_eq!(every(r"a\z", "a\na"), ["a"]);
    assert_eq!(found(r"a\Z", "a\n").as_deref(), Some("a"));
    assert_eq!(found(r"a\z", "a\n"), None);
    assert_eq!(found("a$", "a\r\n").as_deref(), Some("a"));
    assert_eq!(found("a$", "a\nb"), None);
}

#[test]
fn case_insensitive_flag_folds_ascii_only() {
    assert_eq!(found("(?i)abc", "xABCx").as_deref(), Some("ABC"));
    assert_eq!(found("(?i)[a-c]+", "xBaCx").as_deref(), Some("BaC"));
    assert_eq!(found(r"(?i)\w+", "AbZ").as_deref(), Some("AbZ"));
    assert_eq!(found("(?i)x|y", "Y").as_deref(), Some("Y"));
    assert_eq!(found("(?i)é", "É"), None);
    assert_eq!(found("abc", "ABC"), None);
}

#[test]
fn multiline_and_dotall_flags_change_lines_and_dots() {
    assert_eq!(every(r"(?m)^\w+$", "ab\ncd"), ["ab", "cd"]);
    assert!(every(r"^\w+$", "ab\ncd").is_empty());
    assert_eq!(every("(?m)^", "a\r\nb"), ["", ""]);
    assert_eq!(found("(?s)a.b", "a\nb").as_deref(), Some("a\nb"));
    assert_eq!(found("a.b", "a\nb"), None);
}

#[test]
fn comments_flag_ignores_whitespace_and_line_comments() {
    assert_eq!(
        found("(?x) a b # comment\n c", "abc").as_deref(),
        Some("abc")
    );
    assert_eq!(found("(?x)[ a]+", "a a").as_deref(), Some("a"));
    assert_eq!(found(r"(?x)a\ b", "a b").as_deref(), Some("a b"));
}

#[test]
fn flags_are_scoped_to_their_group_and_can_be_turned_off() {
    assert_eq!(found("a(?i:b)c", "aBc").as_deref(), Some("aBc"));
    assert_eq!(found("a(?i:b)c", "aBC"), None);
    assert_eq!(found("(?i)a(?-i)b", "Ab").as_deref(), Some("Ab"));
    assert_eq!(found("(?i)a(?-i)b", "AB"), None);
    assert_eq!(found("(a(?i)b)c", "aBC"), None);
    assert_eq!(found("(a(?i)b)c", "aBc").as_deref(), Some("aBc"));
    assert_eq!(found("(?is)a.", "A\n").as_deref(), Some("A\n"));
}

#[test]
fn quotes_are_literal_and_a_quantifier_takes_their_last_character() {
    assert_eq!(found(r"\Qa.b\E", "a.b").as_deref(), Some("a.b"));
    assert_eq!(found(r"\Qa.b\E", "axb"), None);
    assert_eq!(found(r"(?x)\Q a\E", " a").as_deref(), Some(" a"));
    assert_eq!(found(r"\Qab\E+", "abbb").as_deref(), Some("abbb"));
    assert_eq!(found(r"x\Q(", "x(").as_deref(), Some("x("));
    assert_eq!(found(r"(?i)\Qab\E", "AB").as_deref(), Some("AB"));
}

/// The capture spans of the leftmost match, as texts.
fn groups(source: &str, text: &str) -> Vec<Option<String>> {
    let pattern = Pattern::compile(source).expect(source);
    let chars: Vec<char> = text.chars().collect();
    let caps = pattern.find(&chars, 0).expect(source);
    let text_of = |(start, end): (usize, usize)| chars[start..end].iter().collect();
    caps.into_iter().map(|span| span.map(text_of)).collect()
}

#[test]
fn an_empty_last_iteration_keeps_its_captures_as_in_java() {
    let some = |items: &[&str]| -> Vec<Option<String>> {
        items.iter().map(|s| Some(s.to_string())).collect()
    };
    assert_eq!(groups("(a*)*b", "aaab"), some(&["aaab", ""]));
    assert_eq!(groups("(a|)*b", "aab"), some(&["aab", ""]));
    assert_eq!(groups("(a?)*", "aa"), some(&["aa", ""]));
    assert_eq!(groups("(a*)+", "b"), some(&["", ""]));
    assert_eq!(groups("(a*)*?b", "aab"), some(&["aab", "aa"]));
    assert_eq!(groups("(?:(a)|b)*", "ab"), some(&["ab", "a"]));
}

//! Unit tests of the build-time regex parser (#429), declared by `pattern.rs`.

use super::parse::{ClassItem, Node, Parser, Perl};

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
        }]
    );
}

#[test]
fn constructs_outside_the_subset_name_what_is_unsupported() {
    for (source, construct) in [
        ("(?i)a", "grupos"),
        ("a++", "possessivos"),
        (r"\1", "escape"),
        (r"\Qa\E", "escape"),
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
    for source in ["(a", "a)", "*a", "[b-a]", "a{3,1}", "[]"] {
        let error = parse(source).expect_err(source);
        assert!(error.starts_with("regex inválida"), "{source}: {error}");
    }
}

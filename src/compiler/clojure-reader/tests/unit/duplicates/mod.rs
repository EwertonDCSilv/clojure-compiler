//! Unit tests for duplicates.rs.

use super::*;
use crate::read_all;

fn key(source: &str) -> Option<String> {
    let forms = read_all(0, source).expect("deve ler");
    value_key(&forms[0].node)
}

#[test]
fn equal_values_share_a_key() {
    assert_eq!(key("[1 2]"), key("(1 2)"));
    assert_eq!(key("#{1 2}"), key("#{2 1}"));
    assert_eq!(key("{:a 1 :b 2}"), key("{:b 2 :a 1}"));
    assert_eq!(key("^:m x"), key("x"));
    assert_eq!(key("0.0"), key("-0.0"));
    assert_eq!(key("##NaN"), key("##NaN"));
}

#[test]
fn distinct_values_have_distinct_keys() {
    let sources = [
        "1", "1.0", "\\1", "\"1\"", ":1", "nil", "false", "x", "[1]", "#{1}", "{1 1}",
    ];
    let mut keys = sources.map(key).to_vec();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), sources.len());
    assert_ne!(key("a/b"), key("b"));
    assert_ne!(key("##Inf"), key("##-Inf"));
}

#[test]
fn regexes_and_collections_holding_them_have_no_key() {
    assert_eq!(key("#\"a\""), None);
    assert_eq!(key("[1 #\"a\"]"), None);
    assert_eq!(key("{#\"a\" 1}"), None);
}

#[test]
fn first_duplicate_returns_the_earliest_repeat() {
    let forms = read_all(0, "1 2 3 2 1").expect("deve ler");
    let (first, repeated) = first_duplicate(&forms).expect("duplicata");
    assert_eq!((first.span.start, repeated.span.start), (2, 6));
    let forms = read_all(0, "#\"a\" #\"a\" 1").expect("deve ler");
    assert!(first_duplicate(&forms).is_none());
}

#[test]
fn line_column_counts_characters_after_the_last_newline() {
    assert_eq!(line_column("abc", 0), (1, 1));
    assert_eq!(line_column("ab\ncd", 4), (2, 2));
    assert_eq!(line_column("é\nλx", 5), (2, 2));
    assert_eq!(line_column("ab", 9), (1, 3));
    assert_eq!(line_column("ab\rcd", 4), (2, 2));
    assert_eq!(line_column("ab\r\ncd", 5), (2, 2));
}

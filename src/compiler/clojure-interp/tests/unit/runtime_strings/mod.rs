//! Unit tests for runtime_strings.rs: the runtime's `__cljn-str-*`
//! primitives (#1235).

use super::*;

fn s(text: &str) -> Value {
    Value::Str(text.into())
}

fn printed(result: Result<Value, String>) -> String {
    result.map_or_else(|e| format!("error: {e}"), |v| clojure_value::pr_str(&v))
}

#[test]
fn sub_takes_utf16_bounds_and_rejects_bad_ones() {
    assert_eq!(
        printed(sub(&[s("hello"), Value::Int(1), Value::Int(3)])),
        "\"el\""
    );
    assert_eq!(
        printed(sub(&[s("hello"), Value::Int(5), Value::Int(5)])),
        "\"\""
    );
    assert_eq!(
        printed(sub(&[s("aé😀b"), Value::Int(2), Value::Int(4)])),
        "\"😀\""
    );
    assert_eq!(
        printed(sub(&[s("hi"), Value::Float(1.9), Value::Int(2)])),
        "\"i\""
    );
    assert_eq!(
        printed(sub(&[s("hi"), Value::Int(1), Value::Int(3)])),
        "error: subs: índices fora dos limites"
    );
    assert_eq!(
        printed(sub(&[s("hi"), Value::Int(2), Value::Int(1)])),
        "error: subs: índices fora dos limites"
    );
    assert_eq!(printed(sub(&[Value::Nil])), "error: subs: esperava string");
}

#[test]
fn index_of_clamps_its_start_and_returns_nil_when_absent() {
    let at = |hay: &str, needle: &str, from: i64| {
        printed(index_of(&[s(hay), s(needle), Value::Int(from)]))
    };
    assert_eq!(at("abcabc", "c", 0), "2");
    assert_eq!(at("abcabc", "c", 3), "5");
    assert_eq!(at("abc", "z", 0), "nil");
    assert_eq!(at("abc", "a", -4), "0");
    assert_eq!(at("abc", "", 9), "3");
    assert_eq!(at("😀x", "x", 0), "2");
}

#[test]
fn trim_selects_its_ends_and_rule_by_mode() {
    let trimmed = |text: &str, mode: i64| printed(trim(&[s(text), Value::Int(mode)]));
    assert_eq!(trimmed("  a  ", 1), "\"a  \"");
    assert_eq!(trimmed("  a  ", 2), "\"  a\"");
    assert_eq!(trimmed("\u{1}a\u{1}", 3), "\"\u{1}a\u{1}\"");
    assert_eq!(trimmed("\u{1}a\u{1}", 7), "\"a\"");
    assert_eq!(printed(trim(&[s(" a "), Value::Nil])), "\"a\"");
}

#[test]
fn replace_and_case_mapping_follow_the_runtime() {
    assert_eq!(printed(replace(&[s("a.b.c"), s("."), s("-")])), "\"a-b-c\"");
    assert_eq!(printed(replace(&[s("ab"), s(""), s("-")])), "\"-a-b-\"");
    assert_eq!(
        printed(map_text(&[s("aÉz")], "upper", str::to_ascii_uppercase)),
        "\"AÉZ\""
    );
    assert_eq!(
        printed(map_text(&[Value::Int(1)], "lower", str::to_ascii_lowercase)),
        "error: lower: esperava string"
    );
}

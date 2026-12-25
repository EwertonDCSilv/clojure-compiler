//! Unit tests for the build-time `re-pattern`, `re-find`, `re-matches` and `re-seq`.

use super::*;

fn re(source: &str) -> Value {
    Value::Regex(source.into())
}

#[test]
fn re_find_returns_the_match_or_its_groups() {
    assert_eq!(
        re_find(&[re("\\d+"), Value::str("jdk-21")]),
        Ok(Value::str("21"))
    );
    assert_eq!(re_find(&[re("z"), Value::str("abc")]), Ok(Value::Nil));
    let groups = re_find(&[re("(\\d+)-(x)?"), Value::str("a 12- b")]).unwrap();
    let expected = vec![Value::str("12-"), Value::str("12"), Value::Nil];
    assert_eq!(groups, Value::Vector(clojure_value::PVec::from(expected)));
}

#[test]
fn re_find_matches_code_points_and_empty_matches() {
    assert_eq!(
        re_find(&[re("é+"), Value::str("caféé")]),
        Ok(Value::str("éé"))
    );
    assert_eq!(re_find(&[re("x*"), Value::str("abc")]), Ok(Value::str("")));
}

#[test]
fn re_find_rejects_bad_arguments() {
    assert!(re_find(&[re("a")]).unwrap_err().contains("2 argumentos"));
    assert!(re_find(&[Value::str("a"), Value::str("a")]).is_err());
    assert!(re_find(&[re("a"), Value::Nil]).unwrap_err().contains("nil"));
    assert!(re_find(&[re("(?=a)"), Value::str("a")]).is_err());
    assert_eq!(
        re_find(&[re("(?i)a"), Value::str("A")]),
        Ok(Value::str("A"))
    );
}

#[test]
fn re_matches_requires_the_whole_string() {
    let matches = |source: &str, text: &str| re_matches(&[re(source), Value::str(text)]);
    assert_eq!(matches("\\d+", "123"), Ok(Value::str("123")));
    assert_eq!(matches("ab", "abc"), Ok(Value::Nil));
    assert_eq!(matches("bc", "abc"), Ok(Value::Nil));
    assert_eq!(matches("[a-z]+", ""), Ok(Value::Nil));
    assert_eq!(matches("x*", ""), Ok(Value::str("")));
}

#[test]
fn re_matches_backtracks_to_reach_the_end() {
    // A greedy prefix that would stop early must give way to a full match.
    let groups = re_matches(&[re("(a+)(a)"), Value::str("aaa")]).unwrap();
    let expected = vec![Value::str("aaa"), Value::str("aa"), Value::str("a")];
    assert_eq!(groups, Value::Vector(clojure_value::PVec::from(expected)));
    let optional = re_matches(&[re("(x)?y"), Value::str("y")]).unwrap();
    let expected = vec![Value::str("y"), Value::Nil];
    assert_eq!(optional, Value::Vector(clojure_value::PVec::from(expected)));
    assert_eq!(
        re_matches(&[re("a|ab"), Value::str("ab")]),
        Ok(Value::str("ab"))
    );
}

#[test]
fn re_matches_rejects_bad_arguments() {
    assert!(re_matches(&[re("a")])
        .unwrap_err()
        .starts_with("re-matches: esperava 2 argumentos"));
    assert!(re_matches(&[re("a"), Value::Int(1)]).is_err());
}

#[test]
fn re_seq_lists_every_match_or_returns_nil() {
    let printed = |source: &str, text: &str| {
        clojure_value::pr_str(&re_seq(&[re(source), Value::str(text)]).unwrap())
    };
    assert_eq!(printed("[a-z]", "a1b2"), "(\"a\" \"b\")");
    assert_eq!(
        printed("(\\d)(x)?", "1x2"),
        "([\"1x\" \"1\" \"x\"] [\"2\" \"2\" nil])"
    );
    assert_eq!(printed("z", "abc"), "nil");
    assert_eq!(printed("x*", "ab"), "(\"\" \"\" \"\")");
    assert!(re_seq(&[re("a"), Value::Nil]).is_err());
}

#[test]
fn re_pattern_makes_a_regex_of_a_string_or_keeps_a_regex() {
    // Regexes compare by identity, as on the JVM, so compare the printed form.
    let printed = |value: &Value| clojure_value::pr_str(value);
    let made = re_pattern(&[Value::str("\\d+")]).unwrap();
    assert_eq!(printed(&made), "#\"\\d+\"");
    assert_eq!(printed(&re_pattern(&[re("a")]).unwrap()), "#\"a\"");
    assert_eq!(re_find(&[made, Value::str("x42")]), Ok(Value::str("42")));
    assert!(re_pattern(&[Value::Int(1)])
        .unwrap_err()
        .contains("integer"));
    assert!(re_pattern(&[]).unwrap_err().contains("1 argumento"));
}

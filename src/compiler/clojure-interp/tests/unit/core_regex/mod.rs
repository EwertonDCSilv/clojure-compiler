//! Unit tests for the build-time `re-find`.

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
    assert_eq!(groups, Value::Vector(Rc::new(expected)));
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
    assert!(re_find(&[re("(?i)a"), Value::str("A")]).is_err());
}

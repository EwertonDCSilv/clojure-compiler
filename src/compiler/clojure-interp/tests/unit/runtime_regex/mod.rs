//! Unit tests for runtime_regex.rs: the runtime's `__cljn-regex-*`
//! primitives (#1281).

use super::*;

fn s(text: &str) -> Value {
    Value::Str(text.into())
}

fn printed(result: Result<Value, String>) -> String {
    result.map_or_else(|e| format!("error: {e}"), |v| clojure_value::pr_str(&v))
}

fn program(source: &str) -> Value {
    compile(&[s(source)]).expect("programa")
}

fn eval(src: &str) -> Result<String, String> {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.eval_source("test", src)
        .map(|value| clojure_value::pr_str(&value))
        .map_err(|error| error.msg)
}

#[test]
fn find_and_matches_give_cursors_and_groups() {
    let re = program("([a-z]+)([0-9]+)?");
    assert_eq!(
        printed(find(&[re.clone(), s("1ab2c"), Value::Int(0)])),
        "[1 4 \"ab2\" \"ab\" \"2\"]"
    );
    assert_eq!(
        printed(find(&[re.clone(), s("1ab2c"), Value::Int(4)])),
        "[4 5 \"c\" \"c\" nil]"
    );
    assert_eq!(printed(find(&[re.clone(), s("12"), Value::Int(0)])), "nil");
    assert_eq!(
        printed(matches(&[re.clone(), s("ab2")])),
        "[0 3 \"ab2\" \"ab\" \"2\"]"
    );
    assert_eq!(printed(matches(&[re, s("ab2!")])), "nil");
}

#[test]
fn slice_and_next_walk_code_points() {
    assert_eq!(
        printed(slice(&[s("aéb"), Value::Int(1), Value::Int(2)])),
        "\"é\""
    );
    assert_eq!(
        printed(slice(&[s("aéb"), Value::Int(1), Value::Nil])),
        "\"éb\""
    );
    assert_eq!(printed(next(&[s("ab"), Value::Int(1)])), "2");
    assert_eq!(printed(next(&[s("ab"), Value::Int(2)])), "nil");
}

#[test]
fn bad_patterns_programs_and_cursors_fail() {
    assert!(matches!(compile(&[s("(")]), Ok(Value::Str(_))));
    let re = program("a");
    assert!(find(&[re.clone(), s("a"), Value::Int(5)]).is_err());
    assert!(find(&[re, Value::Int(1), Value::Int(0)]).is_err());
    assert!(slice(&[s("ab"), Value::Int(2), Value::Int(1)]).is_err());
    assert!(compile(&[Value::Nil]).is_err());
}

#[test]
fn pattern_and_matcher_members_run_the_compiled_core() {
    let source = "(let [m (.matcher #\"([a-z]+)([0-9]+)?\" \"abc12\")]
                    [(.pattern #\"a.b\") (.matches m) (.group m) (.group m 1) (.group m 2)
                     (.pattern (java.util.regex.Pattern/compile \"x+\"))
                     (instance? java.util.regex.Pattern (java.util.regex.Pattern/compile \"x\"))])";
    assert_eq!(
        eval(source).unwrap(),
        "[\"a.b\" true \"abc12\" \"abc\" \"12\" \"x+\" true]"
    );
}

//! Build-time string and exception methods.

use crate::Interp;
use clojure_value::pr_str;

fn eval(src: &str) -> Result<String, String> {
    let mut it = Interp::with_core().expect("core deve carregar");
    it.eval_source("test", src)
        .map(|value| pr_str(&value))
        .map_err(|error| error.msg)
}

fn printed(src: &str) -> String {
    eval(src).expect("deve avaliar")
}

#[test]
fn string_methods_follow_the_jvm() {
    let cases = [
        ("(.length \"héllo\")", "5"),
        ("(.length \"a😀\")", "3"),
        ("(.isEmpty \"\")", "true"),
        ("(.charAt \"abc\" 1)", "\\b"),
        ("(.substring \"hello\" 1 3)", "\"el\""),
        ("(.substring \"hello\" 2)", "\"llo\""),
        ("(.substring \"hello\" 5)", "\"\""),
        ("(.indexOf \"banana\" \"an\")", "1"),
        ("(.indexOf \"banana\" \\n)", "2"),
        ("(.indexOf \"banana\" \"x\")", "-1"),
        ("(.lastIndexOf \"banana\" \"an\")", "3"),
        ("(.indexOf \"abc\" \"\")", "0"),
        ("(.lastIndexOf \"abc\" \"\")", "3"),
        ("(.contains \"banana\" \"nan\")", "true"),
        ("(.startsWith \"banana\" \"ba\")", "true"),
        ("(.endsWith \"banana\" \"nx\")", "false"),
        ("(.toUpperCase \"aÇb\")", "\"AÇB\""),
        ("(.toLowerCase \"AÇB\")", "\"açb\""),
        ("(.trim \"  a b \\n\")", "\"a b\""),
        ("(.trim \"   \")", "\"\""),
        ("(.equals \"a\" \"a\")", "true"),
        ("(.equals \"a\" :a)", "false"),
    ];
    for (src, expected) in cases {
        assert_eq!(printed(src), expected, "{src}");
    }
}

#[test]
fn exception_messages_are_read() {
    assert_eq!(
        printed("(try (throw (ex-info \"falhou\" {})) (catch Exception e (.getMessage e)))"),
        "\"falhou\""
    );
}

#[test]
fn bad_indices_receivers_and_arguments_fail() {
    let message = eval("(.substring \"abc\" 2 5)").unwrap_err();
    assert!(message.contains("begin 2, end 5, length 3"), "{message}");
    assert!(eval("(.substring \"abc\" 2 1)").is_err());
    assert!(eval("(.substring \"abc\" -1)").is_err());
    let message = eval("(.charAt \"abc\" 3)").unwrap_err();
    assert!(
        message.contains("Index 3 out of bounds for length 3"),
        "{message}"
    );
    assert!(eval("(.length 1)").unwrap_err().contains(".length"));
    assert!(eval("(.length)").is_err());
    assert!(eval("(.indexOf \"abc\" 1)").is_err());
    assert!(eval("(.charAt \"abc\" \"x\")").is_err());
    assert!(eval("(.getMessage \"x\")").is_err());
}

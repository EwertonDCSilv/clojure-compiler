//! Build-time string and exception methods.

use clojure_value::pr_str;

fn eval(src: &str) -> Result<String, String> {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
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
        ("(.indexOf \"a=b\" (int \\=))", "1"),
        ("(.lastIndexOf \"a😀\" 0x1F600)", "1"),
        ("(.indexOf \"abc\" 1)", "-1"),
        ("(.indexOf \"abcb\" \"b\" 2)", "3"),
        ("(.indexOf \"abcb\" \"b\" -5)", "1"),
        ("(.indexOf \"abc\" \"\" 9)", "3"),
        ("(.indexOf \"abc\" \"c\" 9)", "-1"),
        ("(.lastIndexOf \"abcb\" \"b\" 2)", "1"),
        ("(.lastIndexOf \"abcb\" \"b\" -1)", "-1"),
        ("(.lastIndexOf \"abcb\" \"b\" 99)", "3"),
        ("(.lastIndexOf \"abc\" \"\" 1)", "1"),
        ("(.length (doto (StringBuilder.) (.append \"a😀\")))", "3"),
        ("(.substring (StringBuilder. \"hello\") 1 3)", "\"el\""),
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
    assert!(eval("(.indexOf \"abc\" :a)").is_err());
    assert!(eval("(.indexOf \"abc\" -1)").is_err());
    assert!(eval("(.charAt \"abc\" \"x\")").is_err());
    assert!(eval("(.getMessage \"x\")").is_err());
}

#[test]
fn host_values_equal_by_their_class_and_text() {
    let uuid = "#uuid \"550e8400-e29b-41d4-a716-446655440000\"";
    assert_eq!(printed(&format!("(.equals {uuid} {uuid})")), "true");
    let other = "#uuid \"550e8400-e29b-41d4-a716-446655440001\"";
    assert_eq!(printed(&format!("(.equals {uuid} {other})")), "false");
    assert_eq!(printed(&format!("(.equals {uuid} \"x\")")), "false");
}

#[test]
fn strings_are_sequences_of_utf16_units() {
    let cases = [
        (
            r#"(let [s "a😀b"] [(count s) (count (seq s)) (= s (apply str (seq s)))])"#,
            "[4 4 true]",
        ),
        (
            r#"(let [s "a😀b"] [(int (nth s 1)) (int (nth s 2)) (int (get s 3))])"#,
            "[55357 56832 98]",
        ),
        (
            r#"(let [s "a😀b"] (= (str (nth s 1) (nth s 2)) "😀"))"#,
            "true",
        ),
        (r#"(vec (map int "😀"))"#, "[55357 56832]"),
        (
            r#"[(count (subs "a😀b" 0 2)) (= "😀" (str (subs "a😀b" 1 2) (subs "a😀b" 2 3)))]"#,
            "[2 true]",
        ),
        (
            r#"[(int (.charAt "héllo😀" 5)) (.length (.substring "héllo😀" 3))]"#,
            "[55357 4]",
        ),
        (
            r#"[(.startsWith "abc" "bc" 1) (.startsWith "abc" "" 4) (.startsWith "ação 😀!" (subs "😀" 0 1) 5)]"#,
            "[true false true]",
        ),
        (
            r#"[(count "λé") (first "λé") (count (rest "😀"))]"#,
            "[2 \\λ 1]",
        ),
        (r#"(int (char 55357))"#, "55357"),
    ];
    for (src, expected) in cases {
        assert_eq!(printed(src), expected, "{src}");
    }
}

#[test]
fn trim_keeps_an_unchanged_string_and_removes_the_runtime_whitespace() {
    assert_eq!(
        printed(r#"(let [u "😀"] (identical? u (.trim u)))"#),
        "true"
    );
    assert_eq!(
        printed(r#"(mapv int (clojure.string/trim (str " a " (char 31))))"#),
        "[97]"
    );
    assert_eq!(
        printed(r#"(let [u "a"] (identical? u (clojure.string/trim u)))"#),
        "true"
    );
}

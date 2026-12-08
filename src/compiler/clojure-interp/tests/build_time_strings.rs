//! Build-time `clojure.string` and regex matching in the bootstrap interpreter (#429).
//!
//! Expected values are those of Clojure/JVM 1.12.5 for the same expressions.

use clojure_interp::Interp;
use clojure_value::pr_str;

/// Evaluates `body` after an `ns` form that aliases `clojure.string` as `str`.
fn eval(body: &str) -> Result<String, String> {
    let mut interpreter = Interp::with_core()?;
    let source = format!("(ns demo (:require [clojure.string :as str])) {body}");
    interpreter
        .eval_source("demo", &source)
        .map(|value| pr_str(&value))
        .map_err(|error| error.msg)
}

fn check(body: &str, expected: &str) {
    assert_eq!(eval(body).as_deref(), Ok(expected), "{body}");
}

#[test]
fn ring_codec_detects_no_replacement_bug() {
    check(r##"(= "x" (str/replace "x" #"." (fn [x] "$0")))"##, "false");
    check(r##"(str/replace "x" #"." (fn [x] "$0"))"##, r#""$0""#);
}

#[test]
fn replace_accepts_string_char_and_regex_patterns() {
    check(r#"(str/replace "a-b-c" "-" "+")"#, r#""a+b+c""#);
    check(r#"(str/replace "a-b" \- \+)"#, r#""a+b""#);
    check(r##"(str/replace "a1b22" #"\d+" "<$0>")"##, r#""a<1>b<22>""#);
    check(r##"(str/replace "ab" #"(a)(b)" "$2$1")"##, r#""ba""#);
    check(r##"(str/replace "a.b" #"\." "\\$")"##, r#""a$b""#);
    check(
        r##"(str/replace "k=v" #"(\w)=(\w)" (fn [[_ k v]] (str v k)))"##,
        r#""vk""#,
    );
    check(r##"(clojure.string/replace "aa" #"a" "b")"##, r#""bb""#);
}

#[test]
fn regex_matching_follows_java_priority_and_line_rules() {
    check(r##"(str/replace "ab" #"a|ab" "X")"##, r#""Xb""#);
    check(r##"(str/replace "baa" #"a*" "-")"##, r#""-b--""#);
    check(r##"(str/replace "a\nb" #"a$" "X")"##, r#""a\nb""#);
    check(r##"(str/replace "a\n" #"a$" "X")"##, r#""X\n""#);
    check(r##"(str/replace "a\rb" #"." "x")"##, r#""x\rx""#);
    check(r##"(str/replace "aaa" #"a{1,2}?" "x")"##, r#""xxx""#);
    check(r##"(str/replace "x1 y2" #"[^\d\s]" "_")"##, r#""_1 _2""#);
    check(r##"(str/replace "ab ba" #"\bb" "B")"##, r#""ab Ba""#);
}

#[test]
fn split_join_and_case_functions_match_the_jvm() {
    check(r##"(str/split "a,b,,c,," #",")"##, r#"["a" "b" "" "c"]"#);
    check(r##"(str/split "" #",")"##, r#"[""]"#);
    check(r##"(str/split "a1b2c" #"\d" 2)"##, r#"["a" "b2c"]"#);
    check(r#"(str/join ", " [1 2 3])"#, r#""1, 2, 3""#);
    check(r#"(str/join [1 "b" nil])"#, r#""1b""#);
    check(r#"(str/lower-case "AbC")"#, r#""abc""#);
    check(r#"(str/upper-case "AbC")"#, r#""ABC""#);
    check(r#"(str/trim "  x y \n")"#, r#""x y""#);
    check(
        r#"[(str/blank? " ") (str/blank? nil) (str/blank? "a")]"#,
        "[true true false]",
    );
    check(
        r#"[(str/starts-with? "abc" "ab") (str/ends-with? "abc" "bc") (str/includes? "abc" "d")]"#,
        "[true true false]",
    );
}

#[test]
fn constructs_outside_the_build_time_subset_are_reported() {
    let error = eval(r##"(str/replace "ab" #"a(?=b)" "x")"##).unwrap_err();
    assert!(error.contains("regex em build-time não suporta"), "{error}");
    let error = eval(r#"(str/replace "a" "b")"#).unwrap_err();
    assert!(error.contains("aridade"), "{error}");
}

#[test]
fn replace_converts_a_non_string_input_with_str() {
    check(r#"(str/replace 1 "a" "b")"#, r#""1""#);
}

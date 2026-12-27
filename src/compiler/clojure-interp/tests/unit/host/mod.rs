//! Unit tests for the build-time host natives.

use crate::test_support::with_core;
use clojure_value::pr_str;

/// The printed value of `source` in an interpreter with the core.
fn printed(source: &str) -> String {
    let mut it = with_core().expect("core deve carregar");
    pr_str(&it.eval_source("test", source).expect("deve avaliar"))
}

#[test]
fn parse_int_reads_signed_digits_in_a_radix() {
    assert_eq!(
        printed(
            "[(Integer/parseInt \"21\") (Integer/parseInt \"+7\") (Integer/parseInt \"-ff\" 16) \
             (Integer/parseInt \"z\" 36) (Integer/parseInt \"-2147483648\")]"
        ),
        "[21 7 -255 35 -2147483648]"
    );
}

#[test]
fn parse_int_throws_a_catchable_number_format_exception() {
    // The compiled core's member throws it, as on the JVM (#1280).
    let parse = |text: &str| {
        printed(&format!(
            "(try (Integer/parseInt {text:?}) \
               (catch NumberFormatException e (.getMessage e)))"
        ))
    };
    let message = |text: &str| format!("\"For input string: \\\"{text}\\\"\"");
    for text in ["2147483648", "12a", "", "-", " 1"] {
        assert_eq!(parse(text), message(text), "{text:?}");
    }
}

#[test]
fn boolean_value_of_takes_strings_booleans_and_nil() {
    assert_eq!(
        printed("[(Boolean/valueOf \"TRUE\") (Boolean/valueOf \"yes\") (Boolean/valueOf nil) (Boolean/valueOf true) (Boolean/valueOf false)]"),
        "[true false false true false]"
    );
}

#[test]
fn system_properties_take_a_default_and_getenv_gives_the_environment() {
    assert_eq!(
        printed("[(System/getProperty \"cljn.surely.unset\" \"fallback\") (System/getProperty \"file.separator\") (= \"\\n\" (System/getProperty \"line.separator\")) (map? (System/getenv))]"),
        "[\"fallback\" \"/\" true true]"
    );
}

#[test]
fn compiled_getenv_helpers_use_the_same_environment_as_system() {
    assert_eq!(
        printed("[(= (System/getenv) (process-environment))
                   (= (System/getenv \"CLJN_TEST_UNSET_37C093\") (getenv \"CLJN_TEST_UNSET_37C093\"))]"),
        "[true true]"
    );
}

//! Unit tests for jvm_link.rs (#459).

use super::*;

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn take_options_extracts_bridge_flags_and_keeps_the_rest_in_order() {
    let args = strings(&[
        "app.clj",
        "--jvm-interop",
        "-o",
        "out",
        "--jvm-classpath",
        "a.jar:b",
    ]);
    let (rest, options) = take_options(&args).expect("valid flags");
    assert_eq!(rest, strings(&["app.clj", "-o", "out"]));
    assert!(options.enabled);
    assert_eq!(options.classpath.as_deref(), Some("a.jar:b"));
}

#[test]
fn take_options_defaults_to_no_bridge() {
    let (rest, options) = take_options(&strings(&["app.clj"])).expect("valid");
    assert_eq!(rest, strings(&["app.clj"]));
    assert_eq!(options, JvmOptions::default());
}

#[test]
fn take_options_rejects_a_classpath_without_value_or_bridge() {
    let missing = take_options(&strings(&["--jvm-interop", "--jvm-classpath"]));
    assert_eq!(missing.unwrap_err(), "--jvm-classpath requer um classpath");
    let alone = take_options(&strings(&["--jvm-classpath", "a.jar"]));
    assert_eq!(alone.unwrap_err(), "--jvm-classpath requer --jvm-interop");
}

#[test]
fn runtime_without_bridge_is_the_plain_runtime() {
    let link = runtime(&JvmOptions::default(), Path::new("/nonexistent")).expect("no JDK needed");
    assert_eq!(link.source, clojure_codegen::RUNTIME_C);
    assert!(link.cc_args.is_empty());
}

#[test]
fn bridge_prelude_defines_bytes_length_and_escaped_classpath() {
    let prelude = bridge_prelude(&[0xCA, 0xFE], Some("a \"b\"\\c\u{e9}"));
    assert!(
        prelude.contains("cljn_bridge_class[] = {202,254};"),
        "{prelude}"
    );
    assert!(prelude.contains("cljn_bridge_class_len = 2;"), "{prelude}");
    assert!(
        prelude.contains(r#"cljn_jvm_classpath[] = "a \"b\"\\c\303\251";"#),
        "{prelude}"
    );
    assert!(bridge_prelude(&[], None).contains("cljn_jvm_classpath[] = \"\";"));
}

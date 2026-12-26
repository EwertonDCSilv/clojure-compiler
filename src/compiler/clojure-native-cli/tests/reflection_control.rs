//! Build-time reflection warning directives in native projects.

use std::{
    path::Path,
    process::{Command, Output},
};

/// Builds test source in an isolated source root.
fn build(dir: &Path, source: &str) -> Output {
    let input = dir.join("main.clj");
    std::fs::write(&input, source).unwrap();
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(input)
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap()
}

#[test]
fn reflection_warning_directives_compile_in_entry_and_portable_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("library.cljc"),
        "(ns library) #?(:clj (set! *warn-on-reflection* true)) (def value :ok)",
    )
    .unwrap();
    let built = build(
        dir.path(),
        "(ns app (:require [library :as lib]))
         (clojure.core/set! clojure.core/*warn-on-reflection* false)
         (do (set! *warn-on-reflection* true))
         (println lib/value)",
    );
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app")).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b":ok\n");
}

#[test]
fn malformed_directives_and_runtime_assignments_are_distinguished() {
    for (source, expected) in [
        ("(set! *warn-on-reflection* :truthy)", "E0100"),
        ("(set! *warn-on-reflection*)", "E0100"),
        ("(set! *warn-on-reflection* true false)", "E0100"),
        ("(set! other/*warn-on-reflection* true)", "E0160"),
        ("(let [field 0] (set! field 1))", "E0160"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let built = build(dir.path(), source);
        assert_eq!(built.status.code(), Some(1), "{source}");
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert!(stderr.contains(expected), "{source}: {stderr}");
        assert!(stderr.contains("main.clj:1:"), "{stderr}");
    }
}

#[test]
fn nested_reflection_flag_assignments_build_and_return_their_value() {
    let dir = tempfile::tempdir().unwrap();
    let built = build(
        dir.path(),
        "(prn (when true (set! *warn-on-reflection* true)))
         (prn ((fn [] (set! *warn-on-reflection* false))))",
    );
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app")).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"true\nfalse\n");
}

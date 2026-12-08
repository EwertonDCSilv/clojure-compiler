//! Build-time expansion of same-namespace user macros (#212, ADR-0004).
//!
//! The expected output was produced by Clojure/JVM 1.12.5 from the same fixture.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROGRAM: &str = include_str!("fixtures/user_macros/program.clj");
const EXPECTED: &str = include_str!("fixtures/user_macros/program.expected.txt");

/// Creates an isolated scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-user-macros-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Builds `source` as `main.clj` inside `dir` and returns the compiler output.
fn build(dir: &Path, source: &str) -> Output {
    let input = dir.join("main.clj");
    std::fs::write(&input, source).unwrap();
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&input)
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap()
}

#[test]
fn local_macros_expand_at_build_time_and_match_jvm_output() {
    let dir = scratch("program");
    let built = build(&dir, PROGRAM);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "stress={stress}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            String::from_utf8(run.stdout).unwrap(),
            EXPECTED,
            "stress={stress}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failing_unbounded_unrepresentable_and_malformed_macros_report_diagnostics() {
    let cases = [
        ("(defmacro boom [] (nth [] 5))\n(boom)", "E0130", "2:1"),
        ("(defmacro twice [x] `(+ ~x ~x))\n(twice)", "E0130", "2:1"),
        (
            "(defmacro forever [] `(forever))\n(forever)",
            "E0131",
            "2:1",
        ),
        ("(defmacro fnval [] (fn [] 1))\n(fnval)", "E0132", "2:1"),
        ("(defmacro)", "E0133", "1:1"),
        ("(defmacro 1 [x] x)", "E0133", "1:11"),
        ("(defmacro m \"doc\")", "E0133", "1:1"),
    ];
    for (index, (source, code, position)) in cases.into_iter().enumerate() {
        let dir = scratch(&format!("error-{index}"));
        let built = build(&dir, source);
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert_eq!(built.status.code(), Some(1), "{source}: {stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{source}: {stderr}"
        );
        assert!(
            stderr.contains(&format!("main.clj:{position}")),
            "{source}: {stderr}"
        );
        assert!(!dir.join("app").exists(), "{source}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_skipped_build_time_definition_reports_its_reason() {
    let dir = scratch("skipped-reason");
    let built = build(
        &dir,
        r##"(ns demo (:require [clojure.string :as str]))
(def ahead? (= "x" (str/replace "ab" #"a(?=b)" "x")))
(defmacro m [] ahead?)
(println (m))
"##,
    );
    let stderr = String::from_utf8_lossy(&built.stderr);
    assert!(!built.status.success());
    assert!(stderr.contains("E0130"), "{stderr}");
    assert!(
        stderr.contains(
            "definições não avaliadas em build-time: ahead? (regex em build-time não suporta"
        ),
        "{stderr}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

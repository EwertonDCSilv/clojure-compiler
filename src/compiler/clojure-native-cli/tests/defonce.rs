//! Native initialization and diagnostics for static top-level defonce forms.

use std::{
    path::Path,
    process::{Command, Output},
};

/// Writes the program into the test directory and builds it through the CLI.
fn build(dir: &Path, program: &str) -> Output {
    let input = dir.join("main.clj");
    std::fs::write(&input, program).unwrap();
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(input)
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap()
}

#[test]
fn defonce_initializes_each_namespace_once_in_source_order() {
    let dir = tempfile::tempdir().unwrap();
    let built = build(
        dir.path(),
        r#"
(ns alpha)
(defonce ^{:doc "first token"} token (do (println :alpha) [:alpha]))
(clojure.core/defonce token (throw (ex-info "duplicate" {})))
(def already nil)
(defonce already (throw (ex-info "ordinary def already initialized it" {})))
(defn callable [] :function)
(defonce callable (throw (ex-info "defn already initialized it" {})))
(println token already (callable))
(ns beta)
(defonce token (do (println :beta) [:beta]))
(println alpha/token token)
"#,
    );
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for stress in ["0", "1"] {
        let run = Command::new(dir.path().join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(
            run.stdout,
            b":alpha\n[:alpha] nil :function\n:beta\n[:alpha] [:beta]\n"
        );
    }
}

#[test]
fn malformed_defonce_is_reported_at_the_definition() {
    for source in [
        "(defonce missing)",
        "(defonce other/name 1)",
        "(defonce extra 1 2)",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let built = build(dir.path(), source);
        assert_eq!(built.status.code(), Some(1));
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert!(
            stderr.contains("E0100") && stderr.contains("defonce requer nome simples"),
            "{stderr}"
        );
        assert!(stderr.contains("main.clj:1:1"), "{stderr}");
    }
}

//! `clojure.core`-qualified names compile like their unqualified spelling (#218).
//!
//! Syntax quote qualifies every core reference, so macro output depends on this.
//! The expected output was produced by Clojure/JVM 1.12.5 from the same fixture.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROGRAM: &str = include_str!("fixtures/qualified_core/program.clj");
const EXPECTED: &str = include_str!("fixtures/qualified_core/program.expected.txt");

/// Creates an isolated scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("cljn-qualified-core-{name}-{}", std::process::id()));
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
fn qualified_core_forms_prims_and_values_match_jvm_output() {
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
fn unknown_qualified_core_names_and_other_namespaces_keep_their_errors() {
    for (index, (source, code, fragment)) in [
        ("(clojure.core/no-such-fn 1)", "E0101", "no-such-fn"),
        ("(println clojure.core/no-such-var)", "E0100", "no-such-var"),
        ("(other.ns/let [a 1] a)", "E0101", "let"),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = scratch(&format!("error-{index}"));
        let built = build(&dir, source);
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert_eq!(built.status.code(), Some(1), "{source}: {stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")) && stderr.contains(fragment),
            "{source}: {stderr}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

//! Native sequential destructuring in `let`, `loop`, `fn`, `defn`, and `defn-`.
//!
//! The expected output of the shared fixture was produced by Clojure/JVM 1.12.5
//! (`java -cp 'target/benchmark-clojure/clojure-1.12.5/*' clojure.main
//! tests/fixtures/destructuring/sequential.clj`).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SEQUENTIAL: &str = include_str!("fixtures/destructuring/sequential.clj");
const SEQUENTIAL_EXPECTED: &str = include_str!("fixtures/destructuring/sequential.expected.txt");
const ASSOCIATIVE: &str = include_str!("fixtures/destructuring/associative.clj");
const ASSOCIATIVE_EXPECTED: &str = include_str!("fixtures/destructuring/associative.expected.txt");

/// Creates an isolated scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("cljn-destructuring-{name}-{}", std::process::id()));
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
fn sequential_patterns_match_jvm_output_with_and_without_gc_stress() {
    let dir = scratch("sequential");
    let built = build(&dir, SEQUENTIAL);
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
            SEQUENTIAL_EXPECTED,
            "stress={stress}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn associative_patterns_and_get_defaults_match_jvm_output_with_and_without_gc_stress() {
    let dir = scratch("associative");
    let built = build(&dir, ASSOCIATIVE);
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
            ASSOCIATIVE_EXPECTED,
            "stress={stress}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn malformed_and_unsupported_patterns_report_specific_diagnostics() {
    let cases = [
        ("(let [[a &] [1]] a)", "E0110", "1:10"),
        ("(let [[a & b c] [1]] a)", "E0110", "1:14"),
        ("(let [[a :as] [1]] a)", "E0110", "1:10"),
        ("(let [[a :as v b] [1]] a)", "E0110", "1:16"),
        ("(let [[a :as 1] [1]] a)", "E0110", "1:14"),
        ("(let [[a/b] [1]] 1)", "E0110", "1:8"),
        ("(let* [[a] [1]] a)", "E0110", "1:8"),
        ("(defn f [[x 1]] x)", "E0110", "1:13"),
        ("(defn f [a :as b] a)", "E0110", "1:12"),
        ("(fn [[x 1]] x)", "E0110", "1:9"),
        ("(fn [a & b c] a)", "E0110", "1:12"),
        ("(defn f [a & b c] a)", "E0110", "1:16"),
        ("(fn [a & &] a)", "E0110", "1:10"),
        ("(loop [[a & & b] [1]] a)", "E0110", "1:13"),
        ("(let [[a & {:keys [b]}] [1]] a)", "E0100", "1:12"),
        ("(defn f [& {:keys [a]}] a)", "E0100", "1:12"),
        ("(let [{:syms [a]} {}] a)", "E0100", "1:8"),
        ("(let [{:keys a} {}] a)", "E0110", "1:14"),
        ("(let [{:keys [1]} {}] 1)", "E0110", "1:15"),
        ("(let [{:as 1} {}] 1)", "E0110", "1:12"),
        ("(let [{:or [a 1] :keys [a]} {}] a)", "E0110", "1:12"),
        ("(let [{1 :a} {}] 1)", "E0110", "1:8"),
        ("(let [{:foo [a]} {}] a)", "E0110", "1:8"),
        ("(let [{:keys [a] :as m :as n} {}] a)", "E0110", "1:24"),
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

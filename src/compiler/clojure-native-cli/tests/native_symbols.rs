//! Native symbol values and `quote` of constant data (#214).
//!
//! The expected output was produced by Clojure/JVM 1.12.5 from the same fixture.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROGRAM: &str = include_str!("fixtures/native_symbols/program.clj");
const EXPECTED: &str = include_str!("fixtures/native_symbols/program.expected.txt");

/// Creates an isolated scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("cljn-native-symbols-{name}-{}", std::process::id()));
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
fn quoted_data_and_symbol_functions_match_jvm_output_with_and_without_gc_stress() {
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
fn quoted_regex_and_wrong_symbol_arities_report_diagnostics() {
    for (index, (source, code)) in [
        ("(println '#\"(?=x)\")", "E0150"),
        ("(println (symbol))", "E0105"),
        ("(println (name 'a 'b))", "E0105"),
        ("(println (quote))", "E0105"),
        ("(println (quote a b))", "E0105"),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = scratch(&format!("error-{index}"));
        let built = build(&dir, source);
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert_eq!(built.status.code(), Some(1), "{source}: {stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{source}: {stderr}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

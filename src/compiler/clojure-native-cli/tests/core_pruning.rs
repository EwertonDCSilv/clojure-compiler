//! Pruning of unreachable compiled functions before code generation (#662).
//!
//! The build lowers only the functions that the main body reaches, directly
//! or through other reached functions, so a function nothing references is
//! not compiled. Functions reached only dynamically still run: the fixture's
//! expected output was produced by Clojure/JVM 1.12.5.

use std::path::{Path, PathBuf};
use std::process::Command;

const PROGRAM: &str = include_str!("fixtures/core_pruning/program.clj");
const EXPECTED: &str = include_str!("fixtures/core_pruning/program.expected.txt");

/// Creates an isolated scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-core-pruning-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Builds `source` as `main.clj` in `dir` with `--ir-stats`, and returns the
/// number of compiled function entries the statistics report.
fn compiled_entries(dir: &Path, source: &str) -> u64 {
    let input = dir.join("main.clj");
    let stats = dir.join("stats.json");
    std::fs::write(&input, source).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&input)
        .arg("-o")
        .arg(dir.join("app"))
        .arg("--ir-stats")
        .arg(&stats)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let text = std::fs::read_to_string(stats).unwrap();
    let line = text
        .lines()
        .find(|line| line.contains("\"generic_entries\""))
        .expect("generic_entries in the statistics");
    let digits: String = line.chars().filter(char::is_ascii_digit).collect();
    digits.parse().unwrap()
}

#[test]
fn a_function_nothing_references_is_not_compiled() {
    let dir = scratch("unused");
    let plain = compiled_entries(&dir, "(println 1)");
    let unused = compiled_entries(&dir, "(defn never-called [x] (inc x))\n(println 1)");
    assert_eq!(unused, plain, "an unreferenced defn is lowered");
    let used = compiled_entries(&dir, "(defn called [x] (inc x))\n(println (called 1))");
    assert_eq!(used, plain + 1, "a referenced defn is lowered once");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_small_program_compiles_a_minority_of_the_core() {
    let dir = scratch("minority");
    let plain = compiled_entries(&dir, "(println 1)");
    // Reflection maps every definition to its Var, which keeps them all.
    let reflective = compiled_entries(&dir, "(println (some? (resolve 'map)))");
    assert!(
        plain * 2 < reflective,
        "{plain} entries for (println 1), {reflective} with resolve"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn functions_reached_only_dynamically_run_with_and_without_gc_stress() {
    let dir = scratch("dynamic");
    compiled_entries(&dir, PROGRAM);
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

//! Primitive hints on the integral pipeline (#1530): a `^double` parameter
//! is coerced once at the method entry and is then a proven double, so the
//! arithmetic on it runs unboxed. Its conversion throws as `double` does for
//! nil, a string or a character, converts a ratio, a BigInt and a
//! BigDecimal, and keeps a double argument unchanged; `^long` parameters and
//! results truncate and range-check as on the JVM. Both pipelines print the
//! same, also under `CLJN_GC_STRESS=1`.

use std::path::Path;
use std::process::{Command, Output};

/// Functions with primitive hints, called with every kind of argument.
const PROGRAM: &str = r#"(defn norm [^double x ^double y] (+ (* x x) (* y y)))
(defn same [^double x] x)
(defn scaled ^long [^long n ^double f] (identity (* n f)))
(defn steps [^double x] (loop [x x k 0] (if (< x 1.0) k (recur (/ x 2.0) (inc k)))))
(defn kind [f & args] (try (apply f args) (catch NullPointerException _ :npe) (catch ClassCastException _ :cce) (catch IllegalArgumentException _ :iae)))
(println (norm 3 4) (norm 1/2 2N) (norm 1.5M 0) (same 2.5) (same 7) (identical? (same 2.5) (same 2.5)))
(println (scaled 3.9 2) (scaled -3 0.5) (steps 1000) (steps 1/4) (map same [1 2.0 3/2]))
(println (kind norm nil 1) (kind norm 1 "a") (kind same \a) (kind scaled 1e30 1) (kind scaled 1 1e30) (kind steps nil))
"#;

/// `norm` without its hints: the baseline of the unboxed-operation count.
/// `apply` calls it through its generic entry, so no call site gets a copy
/// of its body with the constant arguments (#515).
const UNHINTED: &str = r#"(defn norm [x y] (+ (* x x) (* y y)))
(println (apply norm [3.0 4.0]))
"#;

/// What [`PROGRAM`] prints, as on the JVM.
const EXPECTED: &str = "25.0 4.25 2.25 2.5 7.0 false\n\
6 -1 10 0 (1.0 2.0 1.5)\n\
:npe :cce :cce :iae 9223372036854775807 :npe\n";

/// Whether a C toolchain is available to link the executable.
fn have_cc() -> bool {
    Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()))
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Builds `source` into `dir/output` with `extra` flags; panics when the
/// build fails.
fn build(dir: &Path, source: &Path, output: &str, extra: &[&str]) {
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(dir.join(output))
        .args(extra)
        .env("CLJN_RUNTIME_CACHE_DIR", dir.join("cache"))
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "build {extra:?}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
}

/// Runs `dir/executable`, with the GC stress mode `stress`.
fn run(dir: &Path, executable: &str, stress: &str) -> Output {
    Command::new(dir.join(executable))
        .env("CLJN_GC_STRESS", stress)
        .output()
        .unwrap()
}

/// The `unboxed_double_operations` of the integral build of `program`.
fn unboxed_operations(dir: &Path, name: &str, program: &str) -> u64 {
    let source = dir.join(format!("{name}.clj"));
    std::fs::write(&source, program).unwrap();
    let stats = dir.join(format!("{name}.json"));
    let stats_flag = stats.to_string_lossy().into_owned();
    let flags = ["--ir-pipeline", "integral", "--ir-stats", &stats_flag];
    build(dir, &source, name, &flags);
    let text = std::fs::read_to_string(&stats).unwrap();
    let field = "\"unboxed_double_operations\": ";
    let start = text.find(field).expect("unboxed_double_operations") + field.len();
    let digits: String = text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap()
}

/// Every function of [`PROGRAM`] prints [`EXPECTED`] on the direct pipeline
/// and on the integral one, at both Cranelift levels, normally and under GC
/// stress.
#[test]
fn coerced_parameters_match_the_direct_pipeline_under_gc_stress() {
    if !have_cc() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.clj");
    std::fs::write(&source, PROGRAM).unwrap();
    build(dir.path(), &source, "direct", &[]);
    build(
        dir.path(),
        &source,
        "integral",
        &["--ir-pipeline", "integral"],
    );
    let speed = ["--ir-pipeline", "integral", "--opt-level", "speed"];
    build(dir.path(), &source, "speed", &speed);
    for stress in ["0", "1"] {
        let direct = run(dir.path(), "direct", stress);
        assert_eq!(String::from_utf8_lossy(&direct.stdout), EXPECTED);
        for executable in ["integral", "speed"] {
            let integral = run(dir.path(), executable, stress);
            let label = format!("{executable}, stress {stress}");
            assert_eq!(integral.stdout, direct.stdout, "{label}");
            assert_eq!(integral.stderr, direct.stderr, "{label}");
            assert_eq!(integral.status.code(), direct.status.code(), "{label}");
        }
    }
}

/// The `^double` parameters of `norm` are proven doubles: its three
/// operations run unboxed, which they do not without the hints. Both
/// programs call `norm` through `apply`, so only its generic entry holds the
/// operations.
#[test]
fn a_double_hint_unboxes_the_arithmetic_on_its_parameter() {
    if !have_cc() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let hinted =
        "(defn norm [^double x ^double y] (+ (* x x) (* y y)))\n(println (apply norm [3.0 4.0]))\n";
    let with_hints = unboxed_operations(dir.path(), "hinted", hinted);
    let without = unboxed_operations(dir.path(), "unhinted", UNHINTED);
    assert_eq!(with_hints, without + 3, "{with_hints} vs {without}");
}

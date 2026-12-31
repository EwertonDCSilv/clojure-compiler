//! Regions versioned on a fixnum test on the integral pipeline (#513): a
//! value whose first checked use dominates other checked uses is tested once,
//! and the dominated region runs in a version where it is a fixnum and in one
//! where it is not. Fixnum, double, bigint and ratio arguments, results past
//! `FIXNUM_MAX`, a `long` overflow and invalid arguments behave as on the
//! direct pipeline, also under `CLJN_GC_STRESS=1` with heap values live across
//! the region.

use std::path::Path;
use std::process::{Command, Output};

/// Functions whose arguments have several checked uses.
const PROGRAM: &str = r#"(defn fib [n] (if (< n 2) n (+ (fib (- n 1)) (fib (- n 2)))))
(defn poly [x] (+ (* x x) (* 3 x) (- x 7)))
(defn spread [v x] (let [w (conj v x) a (+ x 1) b (- x 1)] [(peek w) a b (count (conj w (vec (range 20))))]))
(defn step [x] (if (> x 10) (dec x) (inc x)))
(println (fib 20) (fib 10.5) (fib 12N) (fib 21/2))
(println (poly 5) (poly 2.5) (poly 2147483648) (poly 7N) (poly 1/2))
(println (spread [] 4611686018427387903) (spread [1] -4611686018427387904) (spread [] 1.5) (spread [] 3/4))
(println (step 20) (step 3) (step 10.5) (step 11N))
(println (try (poly "a") (catch Exception e :erro)) (try (fib nil) (catch Exception e :erro)))
(println (try (poly 9223372036854775807) (catch ArithmeticException e (ex-message e))))
"#;

/// What [`PROGRAM`] prints.
const EXPECTED: &str = "6765 99.5 144N 199/2\n\
38 9.25 4611686027017322489 70N -19/4\n\
[4611686018427387903 4611686018427387904 4611686018427387902 2] [-4611686018427387904 -4611686018427387903 -4611686018427387905 3] [1.5 2.5 0.5 2] [3/4 7/4 -1/4 2]\n\
19 4 9.5 10N\n\
:erro :erro\n\
long overflow\n";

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

/// Every function of [`PROGRAM`] prints [`EXPECTED`] on the direct pipeline
/// and on the integral one, at both Cranelift levels, normally and under GC
/// stress.
#[test]
fn versioned_regions_match_the_direct_pipeline_under_gc_stress() {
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

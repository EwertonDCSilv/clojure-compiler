//! Short-circuit joins threaded and loops versioned on a double test of the
//! invariants they unbox on the integral pipeline (#1529): `or` and `and`
//! branch on their tests directly, and a loop whose body converts a value
//! defined before it runs in a copy that converts it once when it is a boxed
//! double. Double, fixnum, ratio and bigint invariants, a loop that leaves
//! before its conversion, a non-number and a loop that allocates behave as
//! on the direct pipeline, also under `CLJN_GC_STRESS=1`.

use std::path::Path;
use std::process::{Command, Output};

/// Loops over invariant numbers, and `and`/`or` read as values.
const PROGRAM: &str = r#"(defn mandel [cr ci]
  (loop [zr 0.0 zi 0.0 k 0]
    (if (or (>= k 50) (> (+ (* zr zr) (* zi zi)) 4.0)) k
      (recur (+ (- (* zr zr) (* zi zi)) cr) (+ (* 2.0 zr zi) ci) (inc k)))))
(defn scale [c n] (loop [i 0 acc []] (if (< i n) (recur (inc i) (conj acc (+ (* c 1.5) i))) acc)))
(defn sum-to [c limit] (loop [z 0.0 k 0] (if (and (< z limit) (< k 1000)) (recur (+ z c) (inc k)) [z k])))
(defn between [x lo hi] [(and (<= lo x) (< x hi)) (or (< x lo) (>= x hi))])
(println (mandel -0.5 0.5) (mandel 0.3 0.6) (mandel 0 0) (mandel 1 1) (mandel 1/4 1/2) (mandel 1N 0N))
(println (scale 0.5 4) (scale 2 3) (scale 1/2 2) (scale "a" 0) (count (scale 0.25 200)))
(println (sum-to 0.75 10.0) (sum-to 3 10) (sum-to 1/3 2) (sum-to 0.001 100.0))
(println (between 5 1 10) (between 0.5 1 10) (between 10 1 10.0))
(println (try (mandel nil 0.5) (catch Exception e :erro)) (try (scale "a" 1) (catch Exception e :erro)))
"#;

/// What [`PROGRAM`] prints, as on the JVM.
const EXPECTED: &str = "50 15 50 2 50 3\n\
[0.75 1.75 2.75 3.75] [3.0 4.0 5.0] [0.75 1.75] [] 200\n\
[10.5 14] [12.0 4] [2.333333333333333 7] [1.0000000000000007 1000]\n\
[true false] [false true] [false true]\n\
:erro :erro\n";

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
fn versioned_double_loops_match_the_direct_pipeline_under_gc_stress() {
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

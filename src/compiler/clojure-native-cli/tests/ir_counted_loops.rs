//! Counted loops on the integral pipeline (#1164): the IR versions a loop
//! whose bound or start is a parameter on a fixnum test of those values, so
//! its counter runs without overflow checks when they are fixnums. The other
//! version runs the original loop, so every bound that is not a fixnum
//! (double, bigint, ratio), a step that may pass `FIXNUM_MAX`, a `long`
//! overflow and an invalid bound behave as on the direct pipeline, also
//! under `CLJN_GC_STRESS=1` with heap values live across the loop.

use std::path::Path;
use std::process::{Command, Output};

/// Counted loops with fixnum and non-fixnum bounds and starts.
const PROGRAM: &str = r#"(defn sum-to [n] (loop [i 0 acc 0] (if (< i n) (recur (inc i) (+ acc i)) acc)))
(defn count-down [n] (loop [i n acc 0] (if (> i 0) (recur (dec i) (+ acc i)) acc)))
(defn by-three [a b] (loop [i a c 0] (if (<= i b) (recur (+ i 3) (inc c)) [i c])))
(defn last-i [n] (loop [i 0] (if (< i n) (recur (inc i)) i)))
(defn near [a b] (loop [i a] (if (<= i b) (recur (inc i)) i)))
(defn below [a b] (loop [i a] (if (< i b) (recur (inc i)) i)))
(defn collect [v n] (let [w (conj v :x)] (loop [i 0 acc []] (if (< i n) (recur (inc i) (conj acc (* i i))) [(peek w) (count acc) (peek acc)]))))
(println (sum-to 1000000) (sum-to 10.5) (sum-to 7N) (sum-to 9/2) (sum-to -5))
(println (count-down 100) (count-down 5.5) (count-down 3N))
(println (by-three 1 100) (by-three 1.0 10) (by-three 4611686018427387900 4611686018427387903))
(println (last-i 10) (last-i 2.5) (last-i 3N) (last-i 7/2))
(println (near 4611686018427387900 4611686018427387903) (below 4611686018427387900 4611686018427387903))
(println (collect [1] 50) (collect [] 2.5))
(println (try (by-three 9223372036854775800 9223372036854775807) (catch ArithmeticException e (ex-message e))))
(println (try (sum-to "a") (catch Exception e :erro)))
"#;

/// What [`PROGRAM`] prints.
const EXPECTED: &str = "499999500000 55 21 10 0\n\
5050 18.0 6N\n\
[103 34] [13.0 4] [4611686018427387906 2]\n\
10 3 3 4\n\
4611686018427387904 4611686018427387903\n\
[:x 50 2401] [:x 3 4]\n\
long overflow\n\
:erro\n";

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

/// Every loop of [`PROGRAM`] prints [`EXPECTED`] on the direct pipeline and
/// on the integral one, at both Cranelift levels, normally and under GC
/// stress.
#[test]
fn versioned_counted_loops_match_the_direct_pipeline_under_gc_stress() {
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

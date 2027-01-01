//! Loops versioned on a vector test of the invariants they count on the
//! integral pipeline (#514): a loop whose body counts a value defined before
//! it runs in a copy that counts it once when it is a persistent vector.
//! Vectors, lists, strings, maps, `nil`, a lazy sequence with a side effect,
//! a value `count` rejects, a loop that leaves before its count and loops
//! that allocate behave as on the direct pipeline, also under
//! `CLJN_GC_STRESS=1`.

use std::path::Path;
use std::process::{Command, Output};

/// Loops over invariant collections.
const PROGRAM: &str = r#"(defn walk [v] (loop [i 0 acc 0] (if (< i (count v)) (recur (inc i) (+ acc (nth v i))) acc)))
(defn widths [v n] (loop [i 0 acc 0] (if (< i n) (recur (inc i) (+ acc (count v))) acc)))
(defn grow [v n] (loop [i 0 out []] (if (< i n) (recur (inc i) (conj out [i (count v) (vec (range (count v)))])) out)))
(defn pairs [a b] (loop [i 0 j 0 acc []] (cond (>= i (count a)) acc (>= j (count b)) (recur (inc i) 0 acc) :else (recur i (inc j) (conj acc (+ (nth a i) (nth b j)))))))
(println (walk [1 2 3 4]) (walk []) (walk (vec (range 100))) (walk '(5 6 7)) (walk ""))
(println (widths [1 2 3] 4) (widths '(1 2) 3) (widths "abcd" 2) (widths {:a 1 :b 2} 5) (widths nil 3) (widths 5 0))
(println (widths (map (fn [x] (print "r") x) [1 2 3]) 3))
(println (count (grow [1 2 3] 50)) (last (grow [9 8] 3)))
(println (pairs [1 2] [10 20 30]) (pairs '(1) [5]) (pairs [] [1]))
(println (try (widths 5 2) (catch Exception e :erro)) (try (walk 7) (catch Exception e :erro)))
"#;

/// What [`PROGRAM`] prints, as on the JVM.
const EXPECTED: &str = "10 0 4950 18 0\n\
12 6 8 10 0 0\n\
rrr9\n\
50 [2 2 [0 1]]\n\
[11 21 31 12 22 32] [6] []\n\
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
fn versioned_count_loops_match_the_direct_pipeline_under_gc_stress() {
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

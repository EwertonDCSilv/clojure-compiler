//! Products of a loop counter strength-reduced on the integral pipeline
//! (#1528): `(* k i)` in a loop whose test bounds `i` becomes a header
//! parameter stepped by `k` times the counter's step. Products by negative
//! constants, two products of one counter, a counter stepped down by 3, a
//! bound that is a parameter (left unreduced), an empty loop, products in a
//! loop that allocates, and an index out of range behave as on the direct
//! pipeline, also under `CLJN_GC_STRESS=1`.

use std::path::Path;
use std::process::{Command, Output};

/// Loops over the products of their counters.
const PROGRAM: &str = r#"(defn g [] (loop [i 0 s 0] (if (< i 50000) (recur (inc i) (+ s (* 2 i))) s)))
(defn h [v] (loop [i 0 s 0] (if (< i 1000) (recur (inc i) (+ s (nth v (+ 1 (* 2 i))))) s)))
(defn k [] (loop [i 10 s 0] (if (> i 0) (recur (- i 3) (+ s (* -4 i) (* i -4))) s)))
(defn f [n] (loop [i 0 s 0] (if (< i n) (recur (inc i) (+ s (* 3 i))) s)))
(defn m [] (loop [i 0 acc []] (if (< i 5) (recur (inc i) (conj acc (* 7 i) (vec (range (* 2 i))))) acc)))
(println (g) (h (vec (range 2001))) (k) (f 10) (f 0) (m))
(println (try (h [1 2 3]) (catch Exception e :erro)))
"#;

/// What [`PROGRAM`] prints, as on the JVM.
const EXPECTED: &str = "2499950000 1000000 -176 135 0 [0 [] 7 [0 1] 14 [0 1 2 3] 21 [0 1 2 3 4 5] 28 [0 1 2 3 4 5 6 7]]\n\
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

/// Every function of [`PROGRAM`] prints [`EXPECTED`] on the direct pipeline
/// and on the integral one, at both Cranelift levels, normally and under GC
/// stress.
#[test]
fn reduced_products_match_the_direct_pipeline_under_gc_stress() {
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

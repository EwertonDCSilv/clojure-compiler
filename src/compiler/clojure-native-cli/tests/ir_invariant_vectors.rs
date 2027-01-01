//! Index reads of invariant vectors on the integral pipeline (#1532): a loop
//! whose body reads `(nth v i)` of a value defined before it runs in a copy
//! that reads it as a proven persistent vector, without its pointer and type
//! tests, and without the index's tag test where the index is proven a
//! fixnum. Lists, ASCII strings, `nil`, maps, sub-vectors, transients, an
//! index out of range, a non-fixnum index, and a loop that allocates behave
//! as on the direct pipeline, also under `CLJN_GC_STRESS=1`.

use std::path::Path;
use std::process::{Command, Output};

/// Loops that index invariant collections.
const PROGRAM: &str = r#"(defn walk [v] (loop [i 0 acc 0] (if (< i (count v)) (recur (inc i) (+ acc (nth v i))) acc)))
(defn stride [v n] (loop [i 0 acc 0] (if (< i n) (recur (inc i) (+ acc (nth v (+ 1 (* 2 i))))) acc)))
(defn pick [v ks] (loop [ks ks acc []] (if (seq ks) (recur (rest ks) (conj acc (nth v (first ks)))) acc)))
(defn grow [v n] (loop [i 0 out []] (if (< i n) (recur (inc i) (conj out [(nth v i) (vec (range (nth v i)))])) out)))
(println (walk [1 2 3 4]) (walk []) (walk (vec (range 100))) (walk '(5 6 7)) (walk "") (walk (subvec [1 2 3 4] 1)))
(println (stride (vec (range 21)) 10) (stride '(0 1 2 3 4 5) 2) (pick [:a :b :c] [2 0 1]) (pick "abc" [1 2]))
(println (count (grow [1 2 3] 3)) (last (grow [2 0] 2)))
(println (try (walk 5) (catch Exception e :erro)) (try (stride [1 2] 5) (catch Exception e :erro))
         (try (pick {:a 1} [0]) (catch Exception e :erro))
         (try (walk nil) (catch Exception e :erro)))
"#;

/// What [`PROGRAM`] prints, as on the JVM.
const EXPECTED: &str = "10 0 4950 18 0 9\n\
100 4 [:c :a :b] [b c]\n\
3 [0 []]\n\
:erro :erro :erro 0\n";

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
fn proven_vector_reads_match_the_direct_pipeline_under_gc_stress() {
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

//! `clojure-native build --ir-pipeline integral` (#508): the whole program,
//! compiled core included, through `clojure-ir-lower` and the IR backend, with
//! no pass and no fallback to the direct emitter.
//!
//! - the executable carries the IR backend's `__cljn_ir_main`, which the direct
//!   emitter never defines, so the route is proven, not inferred from output;
//! - stdout, stderr and the exit status equal the direct pipeline's, also under
//!   `CLJN_GC_STRESS=1`, for a program that exercises closures, protocols,
//!   multimethods, variadic functions, exceptions, atoms and lazy sequences;
//! - heap values that the late root stores of #510 cover, in a branch, an
//!   argument or capture, a result, a `finally` and a loop, survive GC stress;
//! - an uncaught exception exits the same way on both pipelines;
//! - the flag stays out of the help, as ADR-0034 D2 requires.

use std::path::Path;
use std::process::{Command, Output};

/// The process entry only the IR backend defines.
const IR_MAIN: &[u8] = b"__cljn_ir_main";

const PROGRAM: &str = r#"(ns pipeline.core)
(defprotocol Shape (area [s]))
(defrecord Square [side] Shape (area [_] (* side side)))
(defmulti describe :kind)
(defmethod describe :circle [_] "circle")
(defmethod describe :default [m] (str "other " (:kind m)))
(defn total [& xs] (reduce + 0 xs))
(defn adder [n] (fn [x] (+ x n)))
(def counter (atom 0))
(defn -main []
  (println (area (->Square 3)) (describe {:kind :circle}) (describe {:kind :box}))
  (println (total) (total 1 2 3) (apply total (range 5)))
  (println (map (adder 10) [1 2 3]) (filter odd? (range 10)))
  (println (try (throw (ex-info "boom" {:n 1}))
                (catch Exception e (str (ex-message e) " " (:n (ex-data e))))
                (finally (swap! counter inc))))
  (println @counter (into {} (map (fn [k] [k (name k)]) [:a :b])) (if (seq []) :a :a))
  (binding [*out* *err*] (println "to stderr")))
(-main)
"#;

/// Heap values that the root plan of #510 stores late or not at all: live in
/// one branch only, an argument and a capture that `argv` and the closure
/// root, a result built across allocations, a value a `finally` reads, and a
/// value defined before a loop that allocates.
const ROOTS: &str = r#"(defn branch [v x] (let [w (conj v x)] (if (nil? x) 0 (count (conj w (vec (range 50)))))))
(defn capture [v] (let [w (conj v 1)] (fn [n] (count (conj w (vec (range n)))))))
(defn result [n] (let [a (vec (range n)) b (into [] (map inc a))] [(count a) (reduce + b)]))
(defn guarded [v] (let [w (conj v 7)] (try (count (vec (range 100))) (finally (println (peek w))))))
(defn looped [v n] (let [w (conj v 9)] (loop [i 0 acc 0] (if (< i n) (recur (inc i) (+ acc (count (conj w i)))) [acc (peek w)]))))
(println (branch [1] nil) (branch [1] 2) ((capture [0]) 30) (result 40))
(println (guarded [1]) (looped [1 2] 25))
"#;

const FAILING: &str = "(defn f [x] (/ 10 x))\n(println (f 2))\n(println (f 0))\n";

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

/// Whether the file at `path` contains the IR backend's entry symbol.
fn names_ir_main(path: &Path) -> bool {
    let bytes = std::fs::read(path).unwrap();
    bytes.windows(IR_MAIN.len()).any(|window| window == IR_MAIN)
}

/// Builds `program` with both pipelines and returns the directory, which
/// holds `direct` and `integral`.
fn build_both(program: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.clj");
    std::fs::write(&source, program).unwrap();
    build(dir.path(), &source, "direct", &[]);
    build(
        dir.path(),
        &source,
        "integral",
        &["--ir-pipeline", "integral"],
    );
    dir
}

/// The integral build is the IR backend's, and it behaves as the direct one,
/// also under GC stress.
#[test]
fn the_integral_pipeline_builds_through_the_ir_and_matches_the_direct_one() {
    if !have_cc() {
        return;
    }
    let dir = build_both(PROGRAM);
    assert!(names_ir_main(&dir.path().join("integral")));
    assert!(!names_ir_main(&dir.path().join("direct")));
    for stress in ["0", "1"] {
        let direct = run(dir.path(), "direct", stress);
        let integral = run(dir.path(), "integral", stress);
        assert_eq!(
            String::from_utf8_lossy(&direct.stdout),
            "9 circle other :box\n0 6 10\n(11 12 13) (1 3 5 7 9)\nboom 1\n1 {:a a, :b b} :a\n"
        );
        assert_eq!(String::from_utf8_lossy(&direct.stderr), "to stderr\n");
        assert_eq!(integral.stdout, direct.stdout, "stress {stress}");
        assert_eq!(integral.stderr, direct.stderr, "stress {stress}");
        assert_eq!(integral.status.code(), direct.status.code());
    }
}

/// The late root stores of #510 keep every heap value of [`ROOTS`] alive under
/// GC stress: the integral executable prints what the direct one does.
#[test]
fn late_root_stores_keep_heap_values_alive_under_gc_stress() {
    if !have_cc() {
        return;
    }
    let dir = build_both(ROOTS);
    let direct = run(dir.path(), "direct", "1");
    assert_eq!(
        String::from_utf8_lossy(&direct.stdout),
        "0 3 3 [40 820]\n7\n100 [100 9]\n"
    );
    for stress in ["0", "1"] {
        let integral = run(dir.path(), "integral", stress);
        assert_eq!(integral.stdout, direct.stdout, "stress {stress}");
        assert_eq!(integral.stderr, direct.stderr, "stress {stress}");
        assert_eq!(integral.status.code(), direct.status.code());
    }
}

/// An uncaught runtime error ends both pipelines' executables the same way.
#[test]
fn an_uncaught_error_exits_the_same_way_on_both_pipelines() {
    if !have_cc() {
        return;
    }
    let dir = build_both(FAILING);
    let direct = run(dir.path(), "direct", "0");
    let integral = run(dir.path(), "integral", "0");
    assert_eq!(String::from_utf8_lossy(&direct.stdout), "5\n");
    assert!(!direct.status.success());
    assert_eq!(integral.stdout, direct.stdout);
    assert_eq!(integral.stderr, direct.stderr);
    assert_eq!(integral.status.code(), direct.status.code());
}

/// The IR baseline has no public spelling before the direct path's
/// retirement, so the help does not list the flag.
#[test]
fn the_help_does_not_list_the_pipeline_flag() {
    let help = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("--help")
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&help.stdout).into_owned() + &String::from_utf8_lossy(&help.stderr);
    assert!(text.contains("--ir-opt"), "{text}");
    assert!(!text.contains("--ir-pipeline"), "{text}");
}

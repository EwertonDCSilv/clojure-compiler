//! Inline keyword reads (#1168): `(:k m)` and `(get m :k)` with a literal
//! keyword read a declared field of a record or an entry of an array map at
//! the index a per-site cell remembers, rechecked against the receiver's own
//! keys, and fall back to the runtime for any other receiver. The program
//! passes records of two layouts, an extension key, array maps with and
//! without the key, a hash map, nil and a record whose keys do not fit the
//! tail of their vector through shared sites, and prints the same on both
//! pipelines, also under `CLJN_GC_STRESS=1`.

use std::path::Path;
use std::process::{Command, Output};

/// Records and maps of several layouts read through shared sites.
const PROGRAM: &str = r#"(defrecord P [x y])
(defrecord Q [y x])
(defrecord R [a b])
(defrecord Wide [f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12 f13 f14 f15 f16 f17 f18 f19 f20 f21 f22 f23 f24 f25 f26 f27 f28 f29 f30 f31 f32])
(defn px [r] (:x r))
(defn wide-ends [w] [(:f0 w) (:f32 w) (get w :f16)])
(println (px (->P 1 2)) (px (->Q 3 4)) (px (->P 5 6)) (px {:x 7}) (px nil) (px (->R 8 9)) (px (assoc (->R 1 2) :x 10)) (px (map->P {:x 11 :y 12 :z 13})) (px (assoc (->P 1 2) :x 14)) (px (dissoc (->P 1 2) :y)) (px {:y 1}) (px {}) (px (->P 16 0)) (px (hash-map :x 17)))
(println (wide-ends (->Wide 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32)) (wide-ends (->P 1 2)))
(println (loop [i 0 acc 0 r (->P 1 2)] (if (< i 100) (recur (inc i) (+ acc (:x r) (get r :y)) (if (even? i) (->Q i 1) (->P 1 i))) acc)))
"#;

/// What [`PROGRAM`] prints, as on the JVM.
const EXPECTED: &str = "1 4 5 7 nil nil 10 11 14 1 nil nil 16 17\n[0 32 16] [nil nil nil]\n4953\n";

/// Whether a C toolchain is available to link the executable.
fn have_cc() -> bool {
    Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()))
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Builds [`PROGRAM`] into `dir/pipeline` on `pipeline` and returns its
/// optimization statistics; panics when the build fails.
fn build(dir: &Path, pipeline: &str) -> String {
    let source = dir.join("program.clj");
    std::fs::write(&source, PROGRAM).unwrap();
    let stats = dir.join(format!("{pipeline}.json"));
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(dir.join(pipeline))
        .args(["--ir-pipeline", pipeline, "--ir-stats"])
        .arg(&stats)
        .env("CLJN_RUNTIME_CACHE_DIR", dir.join("cache"))
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "build {pipeline}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    std::fs::read_to_string(stats).unwrap()
}

/// Runs `dir/executable`, with the GC stress mode `stress`.
fn run(dir: &Path, executable: &str, stress: &str) -> Output {
    Command::new(dir.join(executable))
        .env("CLJN_GC_STRESS", stress)
        .output()
        .unwrap()
}

/// The `inline_keyword_reads` of the statistics `stats`.
fn field_reads(stats: &str) -> u64 {
    let field = "\"inline_keyword_reads\": ";
    let start = stats
        .find(field)
        .expect("inline_keyword_reads in the stats")
        + field.len();
    let digits: String = stats[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap()
}

#[test]
fn literal_keyword_reads_print_as_on_the_jvm() {
    if !have_cc() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    for pipeline in ["direct", "integral"] {
        let stats = build(dir.path(), pipeline);
        assert!(field_reads(&stats) >= 6, "{pipeline}: {stats}");
        for stress in ["0", "1"] {
            let output = run(dir.path(), pipeline, stress);
            assert!(output.status.success(), "{pipeline} stress={stress}");
            assert_eq!(
                String::from_utf8_lossy(&output.stdout),
                EXPECTED,
                "{pipeline} stress={stress}"
            );
        }
    }
}

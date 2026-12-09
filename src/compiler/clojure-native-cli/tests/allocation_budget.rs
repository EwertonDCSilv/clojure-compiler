//! Allocation budgets of hot operations (#470, #471, #472).
//!
//! Each test compiles a program that runs one operation in a loop with the
//! collector disabled (`CLJN_GC_OFF=1`) and prints the growth of the process
//! peak resident set (`VmHWM`) across the loop. Without collection every
//! allocated object stays resident, so the growth bounds the bytes the loop
//! allocates. The 1 MiB budget absorbs page-granular noise while failing any
//! per-iteration allocation: 200,000 iterations of even one 16-byte object
//! exceed it.

use std::path::PathBuf;
use std::process::Command;

/// Iterations of each measured loop.
const ITERATIONS: u32 = 200_000;
/// Largest accepted `VmHWM` growth, in KiB, of an allocation-free loop.
const BUDGET_KIB: i64 = 1024;

/// Program prelude: `hwm-kb` reads the peak resident set in KiB.
const PRELUDE: &str = "(defn hwm-kb []\n  \
     (Long/parseLong (second (re-find #\"VmHWM:\\s+(\\d+) kB\" (slurp \"/proc/self/status\")))))\n";

/// Builds `body`, a `(defn spin [n] ...)` form, and returns the `VmHWM` growth
/// in KiB of `(spin ITERATIONS)` with the collector off.
///
/// # Panics
///
/// Panics when the build or the run fails, or the output is malformed.
fn growth_kib(name: &str, body: &str) -> i64 {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("cljn-alloc-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = format!(
        "{PRELUDE}{body}\n(let [before (hwm-kb) _ (spin {ITERATIONS}) after (hwm-kb)]\n  \
         (println (- after before)))\n"
    );
    std::fs::write(dir.join("main.clj"), source).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(dir.join("app"))
        .env("CLJN_GC_OFF", "1")
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn binary_max_and_min_do_not_allocate() {
    let growth = growth_kib(
        "max-min",
        "(defn spin [n]\n  \
           (loop [i 0 hi 0 lo 0]\n    \
             (if (< i n) (recur (inc i) (max hi i) (min lo (- i))) [hi lo])))",
    );
    assert!(growth < BUDGET_KIB, "(max a b)/(min a b) grew {growth} KiB");
}

#[test]
fn keyword_and_symbol_literals_do_not_allocate() {
    let growth = growth_kib(
        "literals",
        "(defn spin [n]\n  \
           (loop [i 0 hits 0]\n    \
             (if (< i n)\n      \
               (recur (inc i) (if (and (= :hot :hot) (= 'sym 'sym)) (inc hits) hits))\n      \
               hits)))",
    );
    assert!(
        growth < BUDGET_KIB,
        "keyword/symbol literals grew {growth} KiB"
    );
}

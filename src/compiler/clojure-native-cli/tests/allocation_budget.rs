//! Allocation budgets of hot operations (#470, #471, #472, #484, #653).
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

#[test]
fn str_of_a_string_does_not_allocate() {
    // #653: `(str s)` of a string returns `s`, as `String.toString` does.
    let growth = growth_kib(
        "str-string",
        "(defn spin [n]\n  \
           (loop [i 0 s (str \"text\" n)]\n    \
             (if (< i n) (recur (inc i) (str s)) (count s))))",
    );
    assert!(growth < BUDGET_KIB, "(str s) grew {growth} KiB");
}

#[test]
fn reduce_over_a_vector_does_not_allocate_per_item() {
    // #484: 200 folds of a 1,000-item vector, with and without an initial value.
    // A seq of the vector would allocate one cons per item, about 6 MiB here.
    let growth = growth_kib(
        "reduce-vector",
        "(def items (vec (range 1000)))\n\
         (defn spin [n]\n  \
           (loop [i 0 acc 0]\n    \
             (if (< i n)\n      \
               (recur (+ i 2000) (+ acc (reduce + items) (reduce + 0 items)))\n      \
               acc)))",
    );
    assert!(
        growth < BUDGET_KIB,
        "reduce over a vector grew {growth} KiB"
    );
}

#[test]
fn capture_free_functions_passed_to_reduce_do_not_allocate() {
    // #480: a function reference and a capture-free `fn` literal handed to
    // `reduce` are built once; each `Fn` object used to cost one allocation
    // per evaluation, about 400,000 objects here.
    let growth = growth_kib(
        "reduce-function-constant",
        "(def pair [1 2])\n\
         (defn add [a x] (+ a x))\n\
         (defn spin [n]\n  \
           (loop [i 0 acc 0]\n    \
             (if (< i n)\n      \
               (recur (inc i) (+ acc (reduce add 0 pair) (reduce (fn [a x] (+ a x)) 0 pair)))\n      \
               acc)))",
    );
    assert!(
        growth < BUDGET_KIB,
        "function values passed to reduce grew {growth} KiB"
    );
}

#[test]
fn long_vector_literals_build_through_one_transient() {
    // 1,000 literals of 64 dynamic items. A persistent `conj` per item copies
    // the tail and allocates a vector for each item, about 20 KiB per literal;
    // one transient allocates only the trie nodes, about 1.5 KiB per literal.
    let items = vec!["i"; 64].join(" ");
    let growth = growth_kib(
        "long-vector-literal",
        &format!(
            "(defn spin [n]\n  \
               (loop [i 0 acc 0]\n    \
                 (if (< i n)\n      \
                   (recur (+ i 200) (+ acc (nth [{items}] 63)))\n      \
                   acc)))"
        ),
    );
    assert!(
        growth < 4 * BUDGET_KIB,
        "64-item vector literals grew {growth} KiB"
    );
}

//! Allocation budgets of hot operations (#470, #471, #472, #484, #653, #673).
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
    growth_kib_in(name, "", body)
}

/// Like [`growth_kib`], with `header` (such as an `ns` form that requires a
/// library) placed before the prelude.
///
/// # Panics
///
/// Panics when the build or the run fails, or the output is malformed.
fn growth_kib_in(name: &str, header: &str, body: &str) -> i64 {
    growth_kib_built(name, (header, body), &[])
}

/// Like [`growth_kib_in`], building with the extra `options`, such as the
/// IR pipeline.
///
/// # Panics
///
/// Panics when the build or the run fails, or the output is malformed.
fn growth_kib_built(name: &str, (header, body): (&str, &str), options: &[&str]) -> i64 {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("cljn-alloc-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = format!(
        "{header}{PRELUDE}{body}\n(let [before (hwm-kb) _ (spin {ITERATIONS}) after (hwm-kb)]\n  \
         (println (- after before)))\n"
    );
    std::fs::write(dir.join("main.clj"), source).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .args(options)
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
fn integral_double_loops_do_not_allocate() {
    // #1488: in the integral IR pipeline, loop doubles stay unboxed: no box
    // per `+`, `-`, `*`, `/` or `inc`, nor for a fixnum operand.
    let growth = growth_kib_built(
        "double-loop",
        (
            "",
            "(defn spin [n]\n  \
               (loop [i 0 x 0.0 y 1.5]\n    \
                 (if (< i n)\n      \
                   (recur (inc i) (+ (* x 0.5) (/ y 2.0) n) (- (inc y) (* x x)))\n      \
                   (if (> x y) 1 0))))",
        ),
        &["--ir-pipeline", "integral"],
    );
    assert!(
        growth < BUDGET_KIB,
        "integral double loop grew {growth} KiB"
    );
}

#[test]
fn integral_local_tuples_and_records_do_not_allocate() {
    // #1176: a vector literal destructured in the same function and a record
    // read only by its field keywords are replaced by their values.
    let growth = growth_kib_built(
        "local-tuples",
        (
            "",
            "(defrecord Pair [x y])\n\
             (defn spin [n]\n  \
               (loop [i 0 acc 0]\n    \
                 (if (< i n)\n      \
                   (let [[a b] [i (inc i)] v [a b acc] p (->Pair a b)]\n        \
                     (recur (inc i) (+ (:x p) (:y p) (nth v 2) (count v) (v 0))))\n      \
                   acc)))",
        ),
        &["--ir-pipeline", "integral"],
    );
    assert!(
        growth < BUDGET_KIB,
        "integral local tuples grew {growth} KiB"
    );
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
    let growth = growth_kib("reduce-function-constant", FUNCTIONS_PASSED_TO_REDUCE);
    assert!(
        growth < BUDGET_KIB,
        "function values passed to reduce grew {growth} KiB"
    );
}

/// The body shared by the two tests of capture-free functions passed to
/// `reduce`: a var, a `fn` literal and a core function used as a value
/// (`+`, #1475).
const FUNCTIONS_PASSED_TO_REDUCE: &str = "(def pair [1 2])\n\
     (defn add [a x] (+ a x))\n\
     (defn spin [n]\n  \
       (loop [i 0 acc 0]\n    \
         (if (< i n)\n      \
           (recur (inc i) (+ acc (reduce add 0 pair) (reduce (fn [a x] (+ a x)) 0 pair)\n      \
                             (reduce + 0 pair)))\n      \
           acc)))";

#[test]
fn integral_capture_free_functions_passed_to_reduce_do_not_allocate() {
    // #1470: the integral pipeline also builds once a capture-free `fn`
    // literal that `reduce` only calls, as the direct path does (#480). A
    // core function used as a value, such as `+`, is one too (#1475).
    let growth = growth_kib_built(
        "reduce-function-constant-integral",
        ("", FUNCTIONS_PASSED_TO_REDUCE),
        &["--ir-pipeline", "integral"],
    );
    assert!(
        growth < BUDGET_KIB,
        "integral function values passed to reduce grew {growth} KiB"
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

/// Header of the chain budgets: an `ns` form that requires the chain.
const CHAIN_NS: &str = "(ns bench (:require [cljn.pedestal.chain :as chain]))\n";

/// #673: walking a chain allocates no control objects: no list of entered
/// interceptors and no result map. Stage-less interceptors run no `try`.
#[test]
fn interceptor_chain_control_does_not_allocate() {
    let growth = growth_kib_in(
        "chain-control",
        CHAIN_NS,
        "(def interceptors [{:name :a} {:name :b} {:name :c}])\n\
         (def context {:request {}})\n\
         (defn spin [n]\n  \
           (loop [i 0] (when (< i n) (chain/execute context interceptors) (recur (inc i)))))",
    );
    assert!(growth < BUDGET_KIB, "VmHWM grew {growth} KiB");
}

/// #673: a successful chain with two :enter and three :leave stages allocates
/// no more than its five `try` forms alone, so no wrapper map per :enter. The
/// `try` closures themselves are #675.
#[test]
fn successful_interceptor_stages_allocate_only_their_try_forms() {
    let chain = growth_kib_in(
        "chain-stages",
        CHAIN_NS,
        "(def same {:enter (fn [ctx] ctx) :leave (fn [ctx] ctx)})\n\
         (def interceptors [same {:leave (fn [ctx] ctx)} same])\n\
         (def context {:request {}})\n\
         (defn spin [n]\n  \
           (loop [i 0] (when (< i n) (chain/execute context interceptors) (recur (inc i)))))",
    );
    let tries = growth_kib(
        "chain-tries",
        "(defn guarded [f x] (try (f x) (catch Throwable e x)))\n\
         (def context {:request {}})\n\
         (defn spin [n]\n  \
           (loop [i 0]\n    \
             (when (< i n)\n      \
               (dotimes [_ 5] (guarded identity context))\n      \
               (recur (inc i)))))",
    );
    assert!(
        chain < tries + BUDGET_KIB,
        "chain grew {chain} KiB, its try forms alone {tries} KiB"
    );
}

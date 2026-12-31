//! Peak resident set of programs that traverse long sequences (#1472).
//!
//! Each test builds a program that walks a sequence of millions of items and
//! prints its result and the process peak resident set (`VmHWM`). The walk
//! holds only its current position, so a collector that frees the walked
//! prefix keeps the peak bounded; a sequence realized eagerly, or a head kept
//! alive by a root, makes it grow with the length. Each program runs on the
//! direct and the integral pipeline, and under `CLJN_GC_STRESS=1` with a
//! shorter sequence that still exceeds the bound when retained.

use std::path::PathBuf;
use std::process::Command;

/// Largest accepted peak resident set, in KiB.
const PEAK_KIB: i64 = 32 * 1024;
/// Length of the walked sequence without GC stress.
const LENGTH: u64 = 5_000_000;
/// Length of the walked sequence under GC stress, which collects at every
/// safepoint.
const STRESSED_LENGTH: u64 = 1_000_000;

/// Program prelude: `hwm-kb` reads the peak resident set in KiB.
const PRELUDE: &str = "(defn hwm-kb []\n  \
     (Long/parseLong (second (re-find #\"VmHWM:\\s+(\\d+) kB\" (slurp \"/proc/self/status\")))))\n";

/// Builds `body`, which defines `(walk n)`, with `--ir-pipeline pipeline`,
/// runs `(walk length)` with `CLJN_GC_STRESS` set to `stress`, and returns
/// the printed result and peak resident set in KiB.
///
/// # Panics
///
/// Panics when the build or the run fails, or the output is malformed.
fn walk(name: &str, body: &str, pipeline: &str, (stress, length): (&str, u64)) -> (String, i64) {
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "cljn-retention-{name}-{pipeline}-{stress}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = format!("{PRELUDE}{body}\n(let [r (walk {length})] (println r (hwm-kb)))\n");
    std::fs::write(dir.join("main.clj"), source).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .args(["--ir-pipeline", pipeline])
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(dir.join("app"))
        .env("CLJN_GC_STRESS", stress)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let output = String::from_utf8(run.stdout).unwrap();
    let (result, peak) = output.trim().rsplit_once(' ').expect("result and peak");
    (result.to_owned(), peak.parse().unwrap())
}

/// Checks that `body` walks within [`PEAK_KIB`] on both pipelines, with and
/// without GC stress, and prints `expected(length)`.
fn assert_constant_memory(name: &str, body: &str, expected: fn(u64) -> String) {
    assert_constant_memory_on(&["direct", "integral"], name, body, expected);
}

/// [`assert_constant_memory`] on the given `pipelines` only.
fn assert_constant_memory_on(
    pipelines: &[&str],
    name: &str,
    body: &str,
    expected: fn(u64) -> String,
) {
    for &pipeline in pipelines {
        for (stress, length) in [("0", LENGTH), ("1", STRESSED_LENGTH)] {
            let (result, peak) = walk(name, body, pipeline, (stress, length));
            assert_eq!(result, expected(length), "{pipeline}, stress {stress}");
            assert!(
                peak < PEAK_KIB,
                "{name}: pico de {peak} KiB ({pipeline}, stress {stress}, {length} itens)"
            );
        }
    }
}

/// Sum of the items of `(range 0 n step)`.
fn range_sum(n: u64, step: u64) -> String {
    (0..n).step_by(step as usize).sum::<u64>().to_string()
}

/// A finite `range` walked in the function that creates it is realized as
/// it is read (#1509): an eager range would hold every item at once.
#[test]
fn a_finite_range_walked_where_it_is_created_runs_in_constant_memory() {
    let body = "(defn walk [n]\n  \
                (loop [s (seq (range n)) acc 0]\n    \
                (if s (recur (next s) (+ acc (first s))) acc)))";
    assert_constant_memory("range", body, |n| range_sum(n, 1));
}

/// The same with a start, an end and a step, filtered lazily.
#[test]
fn a_stepped_range_filtered_lazily_runs_in_constant_memory() {
    let body = "(defn walk [n]\n  \
                (loop [s (seq (filter even? (range 0 n 3))) acc 0]\n    \
                (if s (recur (next s) (+ acc (first s))) acc)))";
    assert_constant_memory("stepped", body, |n| range_sum(n, 6));
}

/// Sum of the items `0..n`.
fn prefix_sum(n: u64) -> String {
    (0..n).sum::<u64>().to_string()
}

/// A static call passes its arguments through caller shadow-stack slots; the
/// callee releases them once they are in its own frame (#1510), so a seq
/// argument walked by `recur` is not kept alive by the caller.
#[test]
fn a_seq_passed_to_a_static_call_is_not_retained_by_the_caller() {
    let body = "(defn sum-items [s acc]\n  \
                (if-let [s (seq s)] (recur (next s) (+ acc (first s))) acc))\n\
                (defn walk [n] (sum-items (take n (iterate inc 0)) 0))";
    assert_constant_memory("argv", body, prefix_sum);
}

/// A parameter read only by a `loop` initializer is cleared at the entry of
/// the loop, in tail position (#1511); on the integral pipeline, its `argv`
/// word is (#1514).
#[test]
fn a_parameter_read_only_by_a_loop_initializer_is_not_retained() {
    let body = "(defn sum-items [s]\n  \
                (loop [s (seq s) acc 0]\n    \
                (if s (recur (next s) (+ acc (first s))) acc)))\n\
                (defn walk [n] (sum-items (take n (iterate inc 0))))";
    assert_constant_memory("loop-entry", body, prefix_sum);
}

/// `reduce`'s `coll` is cleared at its tail call of the fold (#1511), and its
/// `argv` word on the integral pipeline (#1514).
#[test]
fn reduce_does_not_retain_the_head_of_the_folded_seq() {
    let body = "(defn walk [n] (reduce + (take n (iterate inc 0))))";
    assert_constant_memory("reduce", body, prefix_sum);
}

/// Sum of the odd items of `0..n`.
fn odd_sum(n: u64) -> String {
    (1..n).step_by(2).sum::<u64>().to_string()
}

/// `reduce` over a lazy `filter` of a finite `range`, inside a function: the
/// first program of #1472, which peaked at 505 MB with 5 M items.
#[test]
fn reduce_over_a_filtered_range_runs_in_constant_memory() {
    let body = "(defn walk [n] (reduce + (filter odd? (range n))))";
    assert_constant_memory("filtered-range", body, odd_sum);
}

/// The same fold written in top-level code: `walk` is a macro, so the fold
/// expands in the top-level `let` that the harness evaluates, where #1472
/// measured the same 505 MB.
#[test]
fn a_top_level_reduce_over_a_filtered_range_runs_in_constant_memory() {
    let body = "(defmacro walk [n] `(reduce + (filter odd? (range ~n))))";
    assert_constant_memory("top-level", body, odd_sum);
}

/// Sum over the odd `i` of `0..n` of `i + (i mod 16)`, what the closures of
/// [`closures_mapped_over_a_filtered_range_run_in_constant_memory`] add.
fn closure_sum(n: u64) -> String {
    (1..n)
        .step_by(2)
        .map(|i| i + i % 16)
        .sum::<u64>()
        .to_string()
}

/// Closures called from a lazy `map` over a lazy `filter`, folded by
/// `reduce`: `e11_closures_lazy` of #1472, which peaked at 578 MB on both
/// pipelines while the JVM ran it in 118 MB.
#[test]
fn closures_mapped_over_a_filtered_range_run_in_constant_memory() {
    let body = "(defn walk [n]\n  \
                (let [fs (mapv (fn [k] (fn [x] (+ x k))) (range 16))]\n    \
                (reduce + (map (fn [i] ((nth fs (mod i 16)) i)) (filter odd? (range n))))))";
    assert_constant_memory("closures", body, closure_sum);
}

/// A local read after a loop or a call that is not in tail position, or read
/// by the body of a loop in tail position, stays rooted: under GC stress its
/// value survives every collection.
#[test]
fn a_local_still_read_stays_rooted() {
    let body = "(defn tag-count [tag s]\n  \
                (loop [s (seq s) n 0] (if s (recur (next s) (+ n (count tag))) n)))\n\
                (defn walk [n]\n  \
                (let [items (vec (range 3))\n        \
                c (loop [i 0] (if (< i n) (recur (inc i)) i))\n        \
                d (tag-count (str \"a\" \"b\") (take (quot n 1000) (iterate inc 0)))]\n    \
                (+ c d (reduce + items))))";
    let expected = |n: u64| (n + 2 * (n / 1000) + 3).to_string();
    assert_constant_memory("kept", body, expected);
}

/// Length of the sequence that `apply` spreads: every item becomes an
/// argument on the shadow stack, whose capacity bounds it.
const SPREAD_LENGTH: u64 = 1_000_000;

/// The sequence of `(apply str s)` is not rooted while `str` runs (#1469):
/// `cljn_spread_args` pushes its items as the arguments, so on the integral
/// pipeline a root slot for `s` kept its million realized cells alive for
/// the whole call, a peak about 50% above the direct path's. The peak of
/// the integral pipeline stays within 5% of the direct one. Under GC stress
/// the spread is quadratic, so only the result is checked there, on a
/// shorter sequence.
#[test]
fn the_sequence_spread_by_apply_is_not_retained_during_the_call() {
    let body = "(defn walk [n] (count (apply str (repeat n \"s\"))))";
    let (direct, direct_peak) = walk("apply", body, "direct", ("0", SPREAD_LENGTH));
    let (integral, integral_peak) = walk("apply", body, "integral", ("0", SPREAD_LENGTH));
    assert_eq!(
        (&direct, &integral),
        (&SPREAD_LENGTH.to_string(), &SPREAD_LENGTH.to_string())
    );
    assert!(
        integral_peak * 100 <= direct_peak * 105,
        "apply: pico de {integral_peak} KiB no integral, {direct_peak} KiB no direct"
    );
    for pipeline in ["direct", "integral"] {
        let (result, _) = walk("apply", body, pipeline, ("1", 2_000));
        assert_eq!(result, "2000", "{pipeline}, stress 1");
    }
}

//! Discovery #1204: a measured proof of concept of the bootstrap interpreter
//! using the values of the C runtime instead of `clojure-value`.
//!
//! The PoC times one vector and one map workload in three layers:
//!
//! - `interp`: the bootstrap interpreter evaluating the Clojure loop, end to end;
//! - `value`: the `clojure-value` operations the interpreter's `conj`, `assoc`,
//!   `nth` and `get` perform, without evaluation (copy-on-write vectors and
//!   insertion-ordered pair maps);
//! - `c-runtime`: the same operations through the C runtime's ABI
//!   (`cljn_conj`, `cljn_assoc`, `cljn_nth`, `cljn_get`), with every live
//!   `Value` rooted on the shadow stack around each call. Every crate forbids
//!   `unsafe_code`, so a C driver compiled with the runtime makes the calls a
//!   Rust FFI caller would make, through the same C ABI.
//!
//! The three layers must agree on every checksum. The timings are evidence for
//! ADR-0031, not a gate, so the test is ignored by default:
//!
//! ```text
//! cargo test -p clojure-native-cli --test bootstrap_values_poc -- --ignored --nocapture
//! ```

use clojure_value::Value;
use std::process::Command;
use std::rc::Rc;
use std::time::Instant;

/// The C driver of the `c-runtime` layer: `vector N` or `map N` prints the
/// checksum and the elapsed milliseconds of the workload. GC: `rooted` pushes
/// the live collection around each call, as an FFI caller must; the result
/// stays unrooted only until the next call, which allocates after the push.
const C_DRIVER: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#define FIXN(n) ((Value)(((uintptr_t)(intptr_t)(n) << 1) | 1u))
#define UNFIX(v) ((intptr_t)(v) >> 1)
static double now_ms(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec * 1e3 + (double)t.tv_nsec / 1e6;
}
static long long vector_checksum(long long n) {
    Value v = cljn_vec_empty();
    for (long long i = 0; i < n; i++) {
        cljn_gc_push(v);
        v = cljn_conj(v, FIXN(i));
        cljn_gc_popn(1);
    }
    long long sum = 0;
    for (long long i = 0; i < n; i++) {
        cljn_gc_push(v);
        sum += UNFIX(cljn_nth(v, FIXN(i)));
        cljn_gc_popn(1);
    }
    return sum;
}
static long long map_checksum(long long n) {
    Value m = NIL;
    for (long long i = 0; i < n; i++) {
        cljn_gc_push(m);
        m = cljn_assoc(m, FIXN(i), FIXN(i));
        cljn_gc_popn(1);
    }
    long long sum = 0;
    for (long long i = 0; i < n; i++) {
        cljn_gc_push(m);
        sum += UNFIX(cljn_get(m, FIXN(i)));
        cljn_gc_popn(1);
    }
    return sum;
}
int main(int argc, char **argv) {
    if (argc != 3) {
        return 2;
    }
    long long n = atoll(argv[2]);
    double start = now_ms();
    long long sum = strcmp(argv[1], "map") == 0 ? map_checksum(n) : vector_checksum(n);
    printf("%lld %.3f\n", sum, now_ms() - start);
    return 0;
}
"#;

/// The C runtime with [`C_DRIVER`], built once.
struct CRuntime {
    /// The driver executable.
    driver: std::path::PathBuf,
    /// Keeps the directory of the driver alive.
    _directory: tempfile::TempDir,
}

impl CRuntime {
    /// Compiles `clojure_codegen::RUNTIME_C` and the driver with `cc -O3`, as
    /// the default build compiles the runtime. Panics when the compiler fails.
    fn build() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("driver.c");
        let driver = directory.path().join("driver");
        std::fs::write(&source, format!("{}{C_DRIVER}", clojure_codegen::RUNTIME_C)).unwrap();
        let status = Command::new("cc")
            .args(["-O3", "-o"])
            .arg(&driver)
            .arg(&source)
            .arg("-lm")
            .status()
            .unwrap();
        assert!(status.success());
        CRuntime {
            driver,
            _directory: directory,
        }
    }

    /// The checksum and the milliseconds the driver reports for `workload`.
    fn run(&self, workload: &str, n: i64) -> (i64, f64) {
        let output = Command::new(&self.driver)
            .arg(workload)
            .arg(n.to_string())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        let (sum, ms) = text.trim().split_once(' ').unwrap();
        (sum.parse().unwrap(), ms.parse().unwrap())
    }
}

/// The `clojure-value` work of the interpreter's vector `conj`, which copies
/// the vector, and `nth`.
fn value_vector_checksum(n: i64) -> i64 {
    let mut v: Rc<Vec<Value>> = Rc::new(Vec::new());
    for i in 0..n {
        let mut next = v.as_ref().clone();
        next.push(Value::Int(i));
        v = Rc::new(next);
    }
    (0..n as usize)
        .map(|i| match &v[i] {
            Value::Int(x) => *x,
            _ => 0,
        })
        .sum()
}

/// The `clojure-value` work of the interpreter's map `assoc`, which copies the
/// insertion-ordered pairs and searches them linearly, and `get`.
fn value_map_checksum(n: i64) -> i64 {
    let mut m: Rc<Vec<(Value, Value)>> = Rc::new(Vec::new());
    for i in 0..n {
        let mut next = m.as_ref().clone();
        let key = Value::Int(i);
        match next.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = Value::Int(i),
            None => next.push((key, Value::Int(i))),
        }
        m = Rc::new(next);
    }
    (0..n)
        .map(|i| {
            let key = Value::Int(i);
            match m.iter().find(|(k, _)| *k == key) {
                Some((_, Value::Int(x))) => *x,
                _ => 0,
            }
        })
        .sum()
}

/// The checksum the bootstrap interpreter computes for `program` with `n`.
fn interp_checksum(program: &str, n: i64) -> i64 {
    let mut interp = clojure_interp::Interp::with_core().unwrap();
    let source = program.replace("N", &n.to_string());
    match interp.eval_source("poc.clj", &source).unwrap() {
        Value::Int(x) => x,
        other => panic!("{other:?}"),
    }
}

/// The vector workload as Clojure, with `N` as the size.
const VECTOR_PROGRAM: &str = "(let [v (loop [i 0 v []] (if (< i N) (recur (inc i) (conj v i)) v))]
  (loop [i 0 s 0] (if (< i N) (recur (inc i) (+ s (nth v i))) s)))";

/// The map workload as Clojure, with `N` as the size.
const MAP_PROGRAM: &str = "(let [m (loop [i 0 m {}] (if (< i N) (recur (inc i) (assoc m i i)) m))]
  (loop [i 0 s 0] (if (< i N) (recur (inc i) (+ s (get m i))) s)))";

/// Runs `f`, returning its result and the elapsed milliseconds.
fn timed(f: impl FnOnce() -> i64) -> (i64, f64) {
    let start = Instant::now();
    let result = f();
    (result, start.elapsed().as_secs_f64() * 1000.0)
}

/// A workload, a value layer and the timed run of that layer's checksum.
type Measurement<'a> = (&'static str, &'static str, Box<dyn Fn() -> (i64, f64) + 'a>);

#[test]
#[ignore = "discovery measurement for ADR-0031; run with --ignored --nocapture"]
#[cfg(target_os = "linux")]
fn the_three_value_layers_agree_and_are_timed() {
    let runtime = CRuntime::build();
    println!("| workload | n | layer | ms |");
    println!("| --- | ---: | --- | ---: |");
    for n in [1_000_i64, 4_000, 16_000] {
        let expected = n * (n - 1) / 2;
        let cases: [Measurement<'_>; 6] = [
            (
                "vector",
                "interp",
                Box::new(|| timed(|| interp_checksum(VECTOR_PROGRAM, n))),
            ),
            (
                "vector",
                "value",
                Box::new(|| timed(|| value_vector_checksum(n))),
            ),
            ("vector", "c-runtime", Box::new(|| runtime.run("vector", n))),
            (
                "map",
                "interp",
                Box::new(|| timed(|| interp_checksum(MAP_PROGRAM, n))),
            ),
            ("map", "value", Box::new(|| timed(|| value_map_checksum(n)))),
            ("map", "c-runtime", Box::new(|| runtime.run("map", n))),
        ];
        for (workload, layer, run) in cases {
            let (checksum, ms) = run();
            assert_eq!(checksum, expected, "{workload} {layer} {n}");
            println!("| {workload} | {n} | {layer} | {ms:.2} |");
        }
    }
}

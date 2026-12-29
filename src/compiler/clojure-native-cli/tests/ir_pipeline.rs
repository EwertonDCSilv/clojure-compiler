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
//! - the slow paths of checked fixnum arithmetic (#1452), on overflow, boxed
//!   and non-fixnum numbers, and an invalid operand, match under GC stress;
//! - so do the fast and slow paths of the core calls of `CoreFast` (#1455);
//! - values whose root slots are cleared once dead (#1457), around loops,
//!   landings and slow paths, keep the live ones intact under GC stress;
//! - comparisons fused into their branches (#1463), arguments the call
//!   roots through `argv` (#1464), and values that share a root slot or keep
//!   a slow-path store (#1465) match under GC stress;
//! - a function without a root frame that calls through `argv` returns with
//!   the shadow stack as it found it, so a loop of calls does not overflow it;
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

/// Checked fixnum arithmetic and comparison, which the integral pipeline
/// lowers as `Unary`/`Binary` (#1452), with a heap value live across each
/// slow path: fixnum overflow into a boxed long, `long` overflow caught as an
/// exception, doubles, ratios and bigints, and an operand of invalid type.
const CHECKED: &str = r#"(defn grow [v n] (let [w (conj v n) m (+ n 1)] [(peek w) m]))
(defn over [v n] (let [w (conj v n) m (* n n)] [(count w) m (inc m) (dec (- m))]))
(defn boom [v n] (let [w (conj v n)] (try (* n n) (catch ArithmeticException e [:overflow (peek w) (ex-message e)]))))
(defn mixed [v x] (let [w (conj v x) y (+ x 1) z (< x 2) e (= w [1 x])] [y z e (peek w)]))
(defn bad [v x] (let [w (conj v 5)] (try (+ x 1) (catch Exception e [:erro (peek w)]))))
(defn sum [n] (loop [i 0 acc 0] (if (< i n) (recur (inc i) (+ acc (* i i))) acc)))
(println (grow [0] 4611686018427387903) (grow [] -4611686018427387904))
(println (over [] 3037000499) (over [1] 2147483648) (boom [2] 4294967296))
(println (mixed [1] 1.5) (mixed [1] 1) (mixed [1] 9007199254740993N))
(println (bad [] "a") (bad [] nil) (bad [] 2))
(println (sum 100000) (<= 1 2.0) (>= 3 3) (> 1/2 0.4))
"#;

/// Direct calls to compiled-core arities with an inline fast path, which the
/// integral pipeline lowers as `CoreFast` (#1455): bit operations, shifts at
/// and past the fixnum range, numeric predicates, constant tests, and ASCII
/// and non-ASCII `.charAt`, with the slow path's results and exceptions for
/// bigints, doubles, strings, and nil, and a heap value live across each.
const CORE_FAST: &str = r#"(defn bits [v x y] (let [w (conj v x)] [(bit-and x y) (bit-or x y) (bit-xor x y) (bit-and-not x y) (bit-not x) (peek w)]))
(defn shifts [v x n] (let [w (conj v n)] [(bit-shift-left x n) (bit-shift-right x n) (unsigned-bit-shift-right x n) (peek w)]))
(defn preds [v x] (let [w (conj v x)] [(pos? x) (neg? x) (zero? x) (== x 2) (integer? x) (reduced? x) (some? x) (true? x) (false? x) (count w)]))
(defn tests [v x] (let [w (conj v x)] [(some? x) (true? x) (false? x) (integer? x) (reduced? x) (count w)]))
(defn parity [v x] (let [w (conj v x)] [(even? x) (odd? x) (peek w)]))
(defn ch [v s i] (let [w (conj v i)] [(.charAt s i) (peek w)]))
(defn caught [f] (try (f) (catch Exception e [:erro (ex-message e)])))
(println (bits [] 12 10) (bits [] -1 255) (bits [] 4611686018427387903 -2))
(println (caught #(bits [] 12N 10)) (caught #(bit-and 1.5 2)) (caught #(bit-not "a")))
(println (shifts [] 1 62) (shifts [] 1 63) (shifts [] -8 1) (shifts [] 3 64) (caught #(shifts [] 5N 2)))
(println (preds [] 2) (preds [] -3) (preds [] 0) (preds [] 2.0) (caught #(preds [] nil)))
(println (tests [] nil) (tests [] true) (tests [] false) (tests [] 7) (tests [] (reduced 1)) (preds [] 9223372036854775807) (caught #(pos? "a")))
(println (parity [] 4) (parity [] -3) (parity [] 9223372036854775807) (caught #(even? 1.5)))
(println (ch [] "abc" 1) (ch [] "ação" 1) (caught #(.charAt "abc" 5)) (ch [] "xyz" 2))
(println (loop [i 0 acc 0] (if (< i 100000) (recur (inc i) (+ acc (bit-and i 7) (if (zero? (bit-and i 3)) 1 0))) acc)))
"#;

/// Inline primitives with a fast path, which the integral pipeline lowers as
/// `InlineCall` (#1456): `quot` and `mod` by a variable and by a power of two
/// with negative operands, longs past the fixnum range, a zero divisor,
/// doubles and bigints; `max`/`min` across numeric types; `count` and `nth`
/// of vectors, tries, lists, strings, maps and nil, out of bounds; `zero?`
/// and wrapping `unchecked-inc`, with a heap value live across each. The
/// zero divisor ends the program: neither pipeline lets `catch` take it yet.
const INLINE: &str = r#"(defn divs [v a b] (let [w (conj v a)] [(quot a b) (mod a b) (quot a 8) (mod a 8) (peek w)]))
(defn ext [v a b] (let [w (conj v a)] [(max a b) (min a b) (peek w)]))
(defn cnt [v x] (let [w (conj v 1)] [(count x) (peek w)]))
(defn at [v c i] (let [w (conj v i)] [(nth c i) (peek w)]))
(defn z [v x] (let [w (conj v x)] [(zero? x) (unchecked-inc x) (peek w)]))
(defn caught [f] (try (f) (catch Exception e [:erro (ex-message e)])))
(println (divs [] 17 5) (divs [] -17 5) (divs [] 17 -5) (divs [] -17 -5) (divs [] 9223372036854775807 2))
(println (divs [] 17N 5) (caught #(divs [] 17.5 5)) (caught #(divs [] "a" 2)))
(println (ext [] 1 2) (ext [] 2.5 1) (ext [] -1 1.5) (ext [] 5N 3) (caught #(ext [] nil 1)))
(println (cnt [] [1 2 3]) (cnt [] '(1 2)) (cnt [] nil) (cnt [] "abcd") (cnt [] {:a 1}) (cnt [] (vec (range 100))) (caught #(cnt [] 5)))
(println (at [] [10 20 30] 1) (at [] (vec (range 1000)) 777) (at [] "abc" 2) (at [] '(1 2 3) 2) (caught #(at [] [1] 5)) (caught #(at [] [1] -1)))
(println (z [] 0) (z [] 0.0) (z [] 0N) (z [] 3) (z [] 9223372036854775807) (z [] 1.5) (caught #(z [] nil)))
(println (loop [i 0 acc 0] (if (< i 100000) (recur (inc i) (+ acc (quot i 3) (mod i 16) (max i 5) (min i 2) (count [i]) (nth [i 1] 1) (if (zero? (mod i 7)) 1 0))) acc)))
(println (divs [] 1 0))
"#;

/// Computed vectors, which the integral pipeline builds with one `VectorOf`
/// up to the 32 items of the tail node (#1458): an allocating item in the
/// middle of the literal, nested literals, `vector`, literals of 32 and 33
/// items, a literal built in a loop and one inside a `try`, with a heap value
/// live across each.
const VECTORS: &str = r#"(defn make [d] (if (zero? d) [nil nil] [(make (dec d)) (make (dec d))]))
(defn check [[l r]] (if (nil? l) 1 (+ 1 (check l) (check r))))
(defn mid [v a] (let [w (conj v a)] [a (conj w a) (str a "-" a) [a [a (vec (range 3))]] (peek w)]))
(defn called [a b] (vector a (list a b) b))
(defn wide [a] (let [w [a 1]] [(count [a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a]) (count [a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a]) (peek w)]))
(defn many [n] (loop [i 0 acc []] (if (< i n) (recur (inc i) (conj acc [i (* i i) (str i)])) (count acc))))
(defn guarded [v x] (let [w (conj v x)] (try [(conj w 1) (nth w 5)] (catch Exception e [:pego (peek w) (count [w w])]))))
(println (check (make 10)) (mid [1] 2) (called :a :b) (wide 7))
(println (many 2000) (guarded [] 3) (= [1 2] (vector 1 2)) (nth [(inc 0) (inc 1) (inc 2)] 2))
"#;

/// Heap values that die before allocating code, whose root slots the
/// integral pipeline clears (#1457): finished trees across the next one, a
/// map across the next build, a value dead before an allocating loop, one
/// live only in a `catch`, and one dead before checked arithmetic that
/// overflows on its slow path.
const CLEARS: &str = r#"(defn make [d] (if (zero? d) [nil nil] [(make (dec d)) (make (dec d))]))
(defn check [[l r]] (if (nil? l) 1 (+ 1 (check l) (check r))))
(defn trees [n] (loop [i 0 acc 0] (if (< i n) (recur (inc i) (+ acc (check (make 6)))) acc)))
(defn maps [n] (loop [r 0 acc 0] (if (< r 3) (recur (inc r) (let [m (loop [i 0 m {}] (if (< i n) (recur (inc i) (assoc m i (* 2 i))) m))] (+ acc (get m (dec n))))) acc)))
(defn dead-then-loop [v n] (let [w (conj v n) c (count (conj w 1))] (loop [i 0 acc []] (if (< i c) (recur (inc i) (conj acc (* i 1000000000000))) [c (count acc) (peek acc)]))))
(defn landing [v] (let [w (conj v 7)] (try (count (conj w 1)) (vec (range 50)) (throw (ex-info "x" {})) (catch Exception e [:pego (peek w)]))))
(defn overflowing [v] (let [w (conj v 1) z (count w)] (loop [i 0 x 4611686018427387900] (if (< i 6) (recur (inc i) (+ x 1)) [z x]))))
(println (trees 40) (maps 300) (dead-then-loop [1 2] 30))
(println (landing [1]) (overflowing [5]))
"#;

/// Comparisons and `not` fused into their branches (#1463) on fixnums,
/// doubles, bigints, ratios and an invalid operand; arguments that die at the
/// call that pushes them (#1464), also in a deep recursion; and double loops
/// and sequential values whose root slots are shared (#1465), with a heap
/// value live across each.
const FUSED_AND_SHARED: &str = r#"(defn sgn [v x] (let [w (conj v x)] (cond (< x 0) [:neg (peek w)] (> x 0) [:pos (peek w)] :else [:zero (peek w)])))
(defn notlt [v x y] (let [w (conj v x)] (if (not (< x y)) [:ge (count w)] [:lt (count w)])))
(defn caught [f] (try (f) (catch Exception e [:erro (ex-message e)])))
(println (sgn [] 5) (sgn [] -2.5) (sgn [] 0N) (sgn [] 1/3) (sgn [] -9223372036854775807) (caught #(sgn [] "a")))
(println (notlt [] 1 2) (notlt [] 2.5 1) (notlt [] 3N 3) (notlt [] 1/2 1/3) (caught #(notlt [] nil 1)))
(defn g [x] (count x))
(defn args [v n] (let [w (conj v n)] [(count w) (g (conj w 1)) [w 2]]))
(defn walk [v n] (if (zero? n) (count v) (walk (conj v [n (str n)]) (dec n))))
(defn mandel [cr ci] (loop [zr 0.0 zi 0.0 k 0] (if (or (>= k 50) (> (+ (* zr zr) (* zi zi)) 4.0)) k (recur (+ (- (* zr zr) (* zi zi)) cr) (+ (* 2.0 zr zi) ci) (inc k)))))
(defn grid [n] (loop [y 0 acc 0] (if (< y n) (recur (inc y) (loop [x 0 acc acc] (if (< x n) (recur (inc x) (+ acc (mandel (- (/ (* 3.0 x) n) 2.0) (- (/ (* 2.0 y) n) 1.0)))) acc))) acc)))
(defn reuse [v] (let [a (conj v 1) b (count (conj a 2)) c (conj v 3) d (count (conj c 4))] [b d (* 1.5 b) (peek c)]))
(println (args [] 1) (walk [] 300) (grid 12) (reuse [9]))
"#;

/// A function whose values are all rooted by the calls that push them, so it
/// has no root frame (#1464), called two million times: each call to
/// `reduce` pushes its three arguments, which must be gone when `total`
/// returns, or the shadow stack overflows.
const FRAMELESS: &str = r#"(defn total [v] (reduce + 0 v))
(println (loop [i 0 acc 0] (if (< i 2000000) (recur (inc i) (+ acc (total [i 1]))) acc)))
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
fn checked_arithmetic_slow_paths_match_under_gc_stress() {
    if !have_cc() {
        return;
    }
    let dir = build_both(CHECKED);
    let direct = run(dir.path(), "direct", "1");
    assert_eq!(
        String::from_utf8_lossy(&direct.stdout),
        "[4611686018427387903 4611686018427387904] [-4611686018427387904 -4611686018427387903]\n[1 9223372030926249001 9223372030926249002 -9223372030926249002] [2 4611686018427387904 4611686018427387905 -4611686018427387905] [:overflow 4294967296 long overflow]\n[2.5 true true 1.5] [2 true true 1] [9007199254740994N false true 9007199254740993N]\n[:erro 5] [:erro 5] 3\n333328333350000 true true true\n"
    );
    for stress in ["0", "1"] {
        let integral = run(dir.path(), "integral", stress);
        assert_eq!(integral.stdout, direct.stdout, "stress {stress}");
        assert_eq!(integral.stderr, direct.stderr, "stress {stress}");
        assert_eq!(integral.status.code(), direct.status.code());
    }
}

#[test]
fn core_fast_calls_match_under_gc_stress() {
    if !have_cc() {
        return;
    }
    let dir = build_both(CORE_FAST);
    let direct = run(dir.path(), "direct", "1");
    assert_eq!(
        String::from_utf8_lossy(&direct.stdout),
        "[8 14 6 4 -13 12] [255 -1 -256 -256 0 -1] [4611686018427387902 -1 -4611686018427387903 1 -4611686018427387904 4611686018427387903]\n[:erro bit operation not supported for: class clojure.lang.BigInt] [:erro bit operation not supported for: class java.lang.Double] [:erro bit operation not supported for: class java.lang.String]\n[4611686018427387904 0 0 62] [-9223372036854775808 0 0 63] [-16 -4 9223372036854775804 1] [3 3 3 64] [:erro bit operation not supported for: class clojure.lang.BigInt]\n[true false false true true false true false false 1] [false true false false true false true false false 1] [false false true false true false true false false 1] [true false false true false false true false false 1] [:erro Cannot invoke \"Object.getClass()\" because \"x\" is null]\n[false false false false false 1] [true true false false false 1] [true false true false false 1] [true false false true false 1] [true false false false true 1] [true false false false true false true false false 1] [:erro class java.lang.String cannot be cast to class java.lang.Number (java.lang.String and java.lang.Number are in module java.base of loader 'bootstrap')]\n[true false 4] [false true -3] [false true 9223372036854775807] [:erro Argument must be an integer: 1.5]\n[b 1] [ç 1] [:erro Index 5 out of bounds for length 3] [z 2]\n375000\n"
    );
    for stress in ["0", "1"] {
        let integral = run(dir.path(), "integral", stress);
        assert_eq!(integral.stdout, direct.stdout, "stress {stress}");
        assert_eq!(integral.stderr, direct.stderr, "stress {stress}");
        assert_eq!(integral.status.code(), direct.status.code());
    }
}

#[test]
fn inline_primitives_match_under_gc_stress() {
    if !have_cc() {
        return;
    }
    let dir = build_both(INLINE);
    let direct = run(dir.path(), "direct", "1");
    assert_eq!(
        String::from_utf8_lossy(&direct.stdout),
        "[3 2 2 1 17] [-3 3 -2 7 -17] [-3 -3 2 1 17] [3 -2 -2 7 -17] [4611686018427387903 1 1152921504606846975 7 9223372036854775807]\n[3N 2N 2N 1N 17N] [:erro class java.lang.Double cannot be cast to class java.lang.Number (java.lang.Double and java.lang.Number are in module java.base of loader 'bootstrap')] [:erro class java.lang.String cannot be cast to class java.lang.Number (java.lang.String and java.lang.Number are in module java.base of loader 'bootstrap')]\n[2 1 1] [2.5 1 2.5] [1.5 -1 -1] [5N 3 5N] [:erro Cannot invoke \"Object.getClass()\" because \"x\" is null]\n[3 1] [2 1] [0 1] [4 1] [1 1] [100 1] [:erro count not supported on this type: Long]\n[20 1] [777 777] [c 2] [3 2] [:erro nil] [:erro nil]\n[true 1 0] [true 1.0 0.0] [true 1N 0N] [false 4 3] [false -9223372036854775808 9223372036854775807] [false 2.5 1.5] [:erro Cannot invoke \"Object.getClass()\" because \"x\" is null]\n6667730965\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&direct.stderr),
        "erro: divisão por zero\n"
    );
    for stress in ["0", "1"] {
        let integral = run(dir.path(), "integral", stress);
        assert_eq!(integral.stdout, direct.stdout, "stress {stress}");
        assert_eq!(integral.stderr, direct.stderr, "stress {stress}");
        assert_eq!(integral.status.code(), direct.status.code());
    }
}

#[test]
fn vectors_of_the_tail_width_match_under_gc_stress() {
    if !have_cc() {
        return;
    }
    let dir = build_both(VECTORS);
    let direct = run(dir.path(), "direct", "1");
    assert_eq!(String::from_utf8_lossy(&direct.stdout), "2047 [2 [1 2 2] 2-2 [2 [2 [0 1 2]]] 2] [:a (:a :b) :b] [32 33 1]\n2000 [:pego 3 2] true 3\n");
    for stress in ["0", "1"] {
        let integral = run(dir.path(), "integral", stress);
        assert_eq!(integral.stdout, direct.stdout, "stress {stress}");
        assert_eq!(integral.stderr, direct.stderr, "stress {stress}");
        assert_eq!(integral.status.code(), direct.status.code());
    }
}

#[test]
fn cleared_root_slots_keep_live_values_under_gc_stress() {
    if !have_cc() {
        return;
    }
    let dir = build_both(CLEARS);
    let direct = run(dir.path(), "direct", "1");
    assert_eq!(
        String::from_utf8_lossy(&direct.stdout),
        "5080 1794 [4 4 3000000000000]\n[:pego 7] [2 4611686018427387906]\n"
    );
    for stress in ["0", "1"] {
        let integral = run(dir.path(), "integral", stress);
        assert_eq!(integral.stdout, direct.stdout, "stress {stress}");
        assert_eq!(integral.stderr, direct.stderr, "stress {stress}");
        assert_eq!(integral.status.code(), direct.status.code());
    }
}

#[test]
fn fused_branches_and_shared_root_slots_match_under_gc_stress() {
    if !have_cc() {
        return;
    }
    let dir = build_both(FUSED_AND_SHARED);
    let direct = run(dir.path(), "direct", "1");
    assert_eq!(
        String::from_utf8_lossy(&direct.stdout),
        "[:pos 5] [:neg -2.5] [:zero 0N] [:pos 1/3] [:neg -9223372036854775807] [:erro class java.lang.String cannot be cast to class java.lang.Number (java.lang.String and java.lang.Number are in module java.base of loader 'bootstrap')]\n[:lt 1] [:ge 1] [:ge 1] [:ge 1] [:erro Cannot invoke \"Object.getClass()\" because \"x\" is null]\n[1 2 [[1] 2]] 300 2519 [3 3 4.5 3]\n"
    );
    for stress in ["0", "1"] {
        let integral = run(dir.path(), "integral", stress);
        assert_eq!(integral.stdout, direct.stdout, "stress {stress}");
        assert_eq!(integral.stderr, direct.stderr, "stress {stress}");
        assert_eq!(integral.status.code(), direct.status.code());
    }
}

#[test]
fn a_function_without_a_root_frame_leaves_the_shadow_stack_balanced() {
    if !have_cc() {
        return;
    }
    let dir = build_both(FRAMELESS);
    let direct = run(dir.path(), "direct", "0");
    assert_eq!(String::from_utf8_lossy(&direct.stdout), "2000001000000\n");
    let integral = run(dir.path(), "integral", "0");
    assert_eq!(
        String::from_utf8_lossy(&integral.stderr),
        String::from_utf8_lossy(&direct.stderr)
    );
    assert_eq!(integral.stdout, direct.stdout);
    assert_eq!(integral.status.code(), direct.status.code());
}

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

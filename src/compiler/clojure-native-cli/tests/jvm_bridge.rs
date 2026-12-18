//! Generic JVM bridge, `build --jvm-interop` (ADR-0024 amendment, #459).
//!
//! Native verification must not require Java. The tests that need a JDK
//! (`javac` and `libjvm`) are `#[ignore]`d and run through
//! `make test-jvm-bridge`. The tests without a JDK run in the default suite.
//! Expected outputs were produced by Clojure 1.12.5 on the JVM.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// `SimpleDateFormat`, `Date`, `TimeZone` and `Locale/US` through the five
/// generic operations, an overload (`format`), a caught `ParseException`, a
/// guarded registered member (`getMessage`) and 2000 short-lived handles for
/// the collector to release.
const DATES: &str = r#"(ns app.dates
  (:import (java.text SimpleDateFormat ParseException)
           (java.util Date TimeZone Locale)))

(defn formatter []
  (let [f (SimpleDateFormat. "EEE, dd MMM yyyy HH:mm:ss zzz" Locale/US)]
    (.setTimeZone f (TimeZone/getTimeZone "GMT"))
    f))

(let [f (formatter)
      d (Date. 0)]
  (println (.format f d))
  (println (.getTime (.parse f "Sun, 06 Nov 1994 08:49:37 GMT")))
  (println (instance? Date d) (instance? Date "x") (instance? java.lang.CharSequence "x"))
  (println (try (.parse f "not a date")
                (catch ParseException e (str "ParseException: " (.getMessage e)))))
  (println (try (Integer/parseInt "x")
                (catch NumberFormatException e (.getMessage e))))
  (println (count (map (fn [i] (.getTime (Date. (long i)))) (range 2000)))))
"#;

/// The JVM output of [`DATES`] (Clojure 1.12.5, OpenJDK 21).
const DATES_EXPECTED: &str = "Thu, 01 Jan 1970 00:00:00 GMT\n784111777000\ntrue false true\n\
ParseException: Unparseable date: \"not a date\"\nFor input string: \"x\"\n2000\n";

/// A fresh scratch directory named after `name`.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-jvm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Builds `source` in `dir` into `dir/app` with the extra build `flags`.
fn build(dir: &Path, source: &str, flags: &[&str]) -> Output {
    std::fs::write(dir.join("main.clj"), source).unwrap();
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .args(flags)
        .output()
        .unwrap()
}

/// Asserts that `output` succeeded and returns its stdout.
fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn default_build_keeps_unregistered_classes_as_e0140() {
    let dir = scratch("default");
    // `SimpleDateFormat` and `Date` are emulated JDK classes by default (#898),
    // so the native registry lacks them only when the emulation is disabled.
    let output = build(&dir, DATES, &["--no-emulated-jdk-classes"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E0140"), "{stderr}");
}

#[test]
fn classpath_without_jvm_interop_is_rejected() {
    let dir = scratch("classpath-alone");
    let output = build(&dir, DATES, &["--jvm-classpath", "x.jar"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--jvm-classpath requer --jvm-interop"),
        "{stderr}"
    );
}

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn bridged_program_matches_the_jvm_under_gc_stress() {
    let dir = scratch("dates");
    stdout(&build(&dir, DATES, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(stdout(&run), DATES_EXPECTED);
    }
}

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn recorded_classpath_loads_third_party_classes() {
    let dir = scratch("classpath");
    let classes = dir.join("classes");
    std::fs::create_dir_all(classes.join("acme")).unwrap();
    let java = classes.join("acme/Greeter.java");
    std::fs::write(
        &java,
        "package acme; public class Greeter {\n\
         public static String greet(String name) { return \"oi, \" + name; } }\n",
    )
    .unwrap();
    let javac = Command::new("javac").arg(&java).status().unwrap();
    assert!(javac.success());
    let source = "(ns app (:import (acme Greeter)))\n(println (Greeter/greet \"mundo\"))\n";
    let classpath = classes.to_str().unwrap();
    stdout(&build(
        &dir,
        source,
        &["--jvm-interop", "--jvm-classpath", classpath],
    ));
    let run = Command::new(dir.join("app")).output().unwrap();
    assert_eq!(stdout(&run), "oi, mundo\n");
}

#[test]
#[ignore = "needs a JDK (javac); run with make test-jvm-bridge"]
fn missing_jvm_is_a_catchable_error() {
    let dir = scratch("no-jvm");
    let source = "(ns app (:import (java.util Date)))\n\
                  (println (try (Date. 0) (catch Exception e (:kind (ex-data e)))))\n\
                  (println :still-running)\n";
    stdout(&build(&dir, source, &["--jvm-interop"]));
    let run = Command::new(dir.join("app"))
        .env_remove("JAVA_HOME")
        .env_remove("CLJN_JVM_LIB")
        .output()
        .unwrap();
    assert_eq!(stdout(&run), ":jvm-unavailable\n:still-running\n");
}

/// Operands without a Java counterpart (#594): the bridge rejects them before
/// any Java code runs, so the list stays empty, and the error names the
/// operand's position and native type. An explicit nil still reaches Java as
/// null. Native-only contract: on the JVM these values are Java objects.
const UNSUPPORTED: &str = r#"(ns app.unsupported (:import (java.util ArrayList Collections)))

(defn rejected [f]
  (try (f) :no-error
       (catch Exception e
         (let [d (ex-data e)] [(:kind d) (:index d) (:native-type d)]))))

(let [l (ArrayList.)]
  (println (rejected #(.add l [1 2])) (str l))
  (println (rejected #(.add l 0 #{1})) (str l))
  (println (rejected #(ArrayList. ["x" "y"])))
  (println (rejected #(Collections/singletonList (fn [] 1))))
  (println (rejected #(.equals {:a 1} l)))
  (println (.add l nil) (str l)))
"#;

/// The native output of [`UNSUPPORTED`].
const UNSUPPORTED_EXPECTED: &str = "[:jvm-unsupported-value 0 :vector] []\n\
[:jvm-unsupported-value 1 :set] []\n\
[:jvm-unsupported-value 0 :vector]\n\
[:jvm-unsupported-value 0 :fn]\n\
[:jvm-unsupported-value :receiver :map]\n\
true [null]\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn unsupported_operands_are_rejected_before_java_runs() {
    let dir = scratch("unsupported");
    stdout(&build(&dir, UNSUPPORTED, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(
            stdout(&run),
            UNSUPPORTED_EXPECTED,
            "CLJN_GC_STRESS={stress}"
        );
    }
}

/// Public interface methods on non-public JDK classes (#595): the iterators of
/// `LinkedHashMap`, `HashMap` and `unmodifiableList`, whose `hasNext`/`next`
/// are declared by package-private classes, and a method that is not public.
const ITERATORS: &str = r#"(ns app.iterators (:import (java.util LinkedHashMap HashMap Collections ArrayList)))

(defn walk [it]
  (loop [out []] (if (.hasNext it) (recur (conj out (str (.next it)))) out)))

(let [lm (doto (LinkedHashMap.) (.put "a" 1) (.put "b" 2))
      hm (doto (HashMap.) (.put "k" 9))
      ul (Collections/unmodifiableList (doto (ArrayList.) (.add "x") (.add "y")))]
  (println (walk (.iterator (.keySet lm))) (walk (.iterator (.values lm)))
           (walk (.iterator (.entrySet lm))))
  (println (walk (.iterator (.keySet hm))) (walk (.iterator (.values hm)))
           (walk (.iterator (.entrySet hm))))
  (println (walk (.iterator ul)) (.size ul))
  (println (try (.removeEldestEntry lm nil)
                (catch IllegalArgumentException e (.getMessage e)))))
"#;

/// The JVM output of [`ITERATORS`] (Clojure 1.12.5, OpenJDK 21).
const ITERATORS_EXPECTED: &str = "[a b] [1 2] [a=1 b=2]\n\
[k] [9] [k=9]\n\
[x y] 2\n\
No matching method removeEldestEntry found taking 1 args for class java.util.LinkedHashMap\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn public_methods_of_non_public_classes_match_the_jvm() {
    let dir = scratch("iterators");
    stdout(&build(&dir, ITERATORS, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(stdout(&run), ITERATORS_EXPECTED, "CLJN_GC_STRESS={stress}");
    }
}

/// Doubles printed and read before and after the first bridge call (#607).
/// Starting the JVM calls `setlocale(LC_ALL, "")`; the native runtime must keep
/// formatting doubles in the C locale, and `format` its `%f`/`%e` text (#649).
const LOCALE: &str = r#"(ns app.locale (:import (java.util UUID)))
(println 12.5 (str 0.1) (pr-str 2.5))
(println (count (str (UUID/randomUUID))))
(println 12.5 (str 0.1) (pr-str 2.5) (* 2 0.75) (format "%.2f %e" 2.675 1.5))
"#;

/// The native output of [`LOCALE`]. Clojure 1.12.5 on OpenJDK 21 prints the
/// same, except `format`, which follows the JVM's default locale there
/// (`2,68 1,500000e+00`); the native `format` always uses an English locale.
const LOCALE_EXPECTED: &str = "12.5 0.1 2.5\n36\n12.5 0.1 2.5 1.5 2.68 1.500000e+00\n";

/// Whether the `pt_BR.UTF-8` locale is installed (`locale -a`).
fn has_pt_br_locale() -> bool {
    Command::new("locale")
        .arg("-a")
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.eq_ignore_ascii_case("pt_BR.utf8"))
        })
        .unwrap_or(false)
}

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn doubles_ignore_the_locale_the_jvm_sets() {
    if !has_pt_br_locale() {
        eprintln!("pulado: locale pt_BR.UTF-8 não instalado");
        return;
    }
    let dir = scratch("locale");
    stdout(&build(&dir, LOCALE, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env_remove("LC_ALL")
            .env_remove("LANG")
            .env("LC_NUMERIC", "pt_BR.UTF-8")
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(stdout(&run), LOCALE_EXPECTED, "CLJN_GC_STRESS={stress}");
    }
}

/// Overload selection (#598). Calls with one most specific overload keep their
/// method; an int/long tie takes the exact `long` overload, as Clojure's compiler
/// does; a tie without an exact overload, such as `print` or the `PrintWriter`
/// constructor with nil, is the catchable `:jvm-ambiguous-member`, before any
/// Java runs. The JVM compiler rejects `(.print pw nil)` with "More than one
/// matching method found: print".
const OVERLOADS: &str = r#"(ns app.overloads (:import (java.io PrintWriter StringWriter)))

(defn ambiguity [f]
  (try (f) :no-error
       (catch Exception e
         (let [d (ex-data e)] [(:kind d) (:class d) (:member d) (:candidates d)]))))

(let [sw (StringWriter.) pw (PrintWriter. sw)]
  (.print pw 1) (.print pw 2.5) (.print pw "s") (.print pw \c) (.print pw true)
  (.println pw 7) (.flush pw)
  (println (pr-str (str sw)) (StrictMath/abs -3) (StrictMath/abs -1.5) (StrictMath/max 2 7))
  (println (ambiguity #(.print pw nil)))
  (println (ambiguity #(PrintWriter. nil)))
  (.flush pw)
  (println (pr-str (str sw))))
"#;

/// The native output of [`OVERLOADS`]: its first line is the JVM's.
const OVERLOADS_EXPECTED: &str = "\"12.5sctrue7\\n\" 3 1.5 7\n\
[:jvm-ambiguous-member java.io.PrintWriter print [print(char[]) print(java.lang.String)]]\n\
[:jvm-ambiguous-member java.io.PrintWriter new [new(java.io.File) new(java.io.OutputStream) new(java.io.Writer) new(java.lang.String)]]\n\
\"12.5sctrue7\\n\"\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn ambiguous_overloads_are_a_deterministic_error() {
    let dir = scratch("overloads");
    stdout(&build(&dir, OVERLOADS, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(stdout(&run), OVERLOADS_EXPECTED, "CLJN_GC_STRESS={stress}");
    }
}

/// Core operations on a handle they do not support (#602): arithmetic, numeric
/// comparison and sequence functions throw the catchable
/// `:jvm-unsupported-operation` with the operation and the handle's class, so
/// `finally` and `with-open` still run. The JVM throws ClassCastException or
/// UnsupportedOperationException here, without this `ex-data`.
const HANDLE_OPERATIONS: &str = r#"(ns app.handle-ops
  (:import (java.math BigDecimal) (java.io IOException StringReader)))

(defn failure [f]
  (try (f) :no-error
       (catch Exception e (let [d (ex-data e)] [(:kind d) (:op d) (:class d)]))))

(let [d (BigDecimal. "1.5")
      cleanup (atom [])
      r (StringReader. "abc")]
  (doseq [f [#(+ d 1) #(- 1 d) #(< 1 d) #(>= d 1) #(inc d) #(quot d 2)
             #(first d) #(rest d) #(count d) #(nth d 0)]]
    (println (failure f)))
  (println (try (try (* d 2) (finally (swap! cleanup conj :finally)))
                (catch Exception _ @cleanup)))
  (println (failure #(with-open [x r] (+ x 1))))
  (println (try (.read r) (catch IOException e (.getMessage e)))))
"#;

/// The native output of [`HANDLE_OPERATIONS`].
const HANDLE_OPERATIONS_EXPECTED: &str = "\
[:jvm-unsupported-operation + java.math.BigDecimal]\n\
[:jvm-unsupported-operation - java.math.BigDecimal]\n\
[:jvm-unsupported-operation < java.math.BigDecimal]\n\
[:jvm-unsupported-operation >= java.math.BigDecimal]\n\
[:jvm-unsupported-operation inc java.math.BigDecimal]\n\
[:jvm-unsupported-operation quot java.math.BigDecimal]\n\
[:jvm-unsupported-operation first java.math.BigDecimal]\n\
[:jvm-unsupported-operation rest java.math.BigDecimal]\n\
[:jvm-unsupported-operation count java.math.BigDecimal]\n\
[:jvm-unsupported-operation nth java.math.BigDecimal]\n\
[:finally]\n\
[:jvm-unsupported-operation + java.io.StringReader]\n\
Stream closed\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn unsupported_handle_operations_are_catchable() {
    let dir = scratch("handle-ops");
    stdout(&build(&dir, HANDLE_OPERATIONS, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(
            stdout(&run),
            HANDLE_OPERATIONS_EXPECTED,
            "CLJN_GC_STRESS={stress}"
        );
    }
}

/// `count`, `get`, `nth`, `contains?` and `empty?` on Java collections (#600)
/// delegate to `size`, `get`, `containsKey`/`contains` and `isEmpty`, with
/// Clojure's `RT` rules: `get` on a `List` is nil, `nth` needs a `RandomAccess`
/// list or an array. Its first five lines are the JVM's; a handle without the
/// interface is `:jvm-unsupported-operation` (#602), where the JVM throws an
/// exception without `ex-data`.
const COLLECTIONS: &str = r#"(ns app.collections
  (:import (java.math BigInteger) (java.util ArrayDeque ArrayList HashMap HashSet)))

(defn failure [f]
  (try (f) :no-error
       (catch Exception e (let [d (ex-data e)] [(:kind d) (:op d) (:class d)]))))

(let [l (doto (ArrayList.) (.add "a") (.add "b"))
      m (doto (HashMap.) (.put "k" 1) (.put "n" nil))
      s (doto (HashSet.) (.add "x"))
      bytes (.toByteArray (BigInteger/valueOf 258))
      e (ArrayList.)]
  (println (count l) (count m) (count s) (count bytes) (count e))
  (println (get m "k") (get m "n" :nf) (get m "z") (get m "z" :nf) (get l 0) (get l 0 :nf))
  (println (nth l 1) (nth l 5 :nf) (nth bytes 0) (nth bytes 1))
  (println (contains? m "k") (contains? m "z") (contains? s "x") (contains? s "y")
           (contains? bytes 1) (contains? bytes 2))
  (println (empty? e) (empty? l) (empty? m) (empty? (HashMap.)))
  (doseq [f [#(count BigInteger/ONE) #(nth (ArrayDeque.) 0) #(contains? l 0)
             #(empty? BigInteger/TEN)]]
    (println (failure f))))
"#;

/// The native output of [`COLLECTIONS`].
const COLLECTIONS_EXPECTED: &str = "2 2 1 2 0\n1 nil nil :nf nil :nf\nb :nf 1 2\n\
true false true false true false\ntrue false false true\n\
[:jvm-unsupported-operation count java.math.BigInteger]\n\
[:jvm-unsupported-operation nth java.util.ArrayDeque]\n\
[:jvm-unsupported-operation contains? java.util.ArrayList]\n\
[:jvm-unsupported-operation empty? java.math.BigInteger]\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn core_collection_functions_reach_java_collections() {
    let dir = scratch("collections");
    // Exercise the generic bridge for BigInteger, including its byte array.
    stdout(&build(
        &dir,
        COLLECTIONS,
        &["--jvm-interop", "--no-emulated-jdk-classes"],
    ));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(
            stdout(&run),
            COLLECTIONS_EXPECTED,
            "CLJN_GC_STRESS={stress}"
        );
    }
}

/// `seq`, `first`, `rest`, `next`, `reduce`, `into`, `doseq`, `vec` and `map`
/// over a Java `Iterable` or `Map` (#599): an `ArrayList`, a `HashMap` (its
/// entries become `[k v]` vectors), its `keySet` and a `Path`, an `Iterable`
/// that is not a `Collection`. The output is the JVM's.
const ITERABLES: &str = r#"(ns app.iterables
  (:import (java.net URI) (java.nio.file Paths) (java.util ArrayList HashMap)))

(let [l (doto (ArrayList.) (.add "a") (.add "b") (.add "c"))
      m (doto (HashMap.) (.put "a" 1) (.put "b" 2))
      p (Paths/get (URI. "file:///usr/lib/jvm"))
      e (ArrayList.)]
  (println (seq l) (first l) (rest l) (next l) (vec l))
  (println (map (juxt key val) m) (key (first m)) (val (first m)) (into {} m) (into [] (.keySet m)))
  (println (reduce str l) (reduce (fn [acc [_ v]] (+ acc v)) 0 m) (map #(str % "!") l))
  (doseq [x l] (print x))
  (println)
  (println (map str p) (count (seq p)) (str (first p)) (str (second p)))
  (println (seq e) (empty? e) (empty? p) (vec e) (next (doto (ArrayList.) (.add 1)))))
"#;

/// The JVM output of [`ITERABLES`] (Clojure 1.12.5, OpenJDK 21).
const ITERABLES_EXPECTED: &str =
    "(a b c) a (b c) (b c) [a b c]\n([a 1] [b 2]) a 1 {a 1, b 2} [a b]\n\
abc 3 (a! b! c!)\nabc\n(usr lib jvm) 3 usr lib\nnil true false [] nil\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn sequence_functions_walk_java_iterables() {
    let dir = scratch("iterables");
    stdout(&build(&dir, ITERABLES, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(stdout(&run), ITERABLES_EXPECTED, "CLJN_GC_STRESS={stress}");
    }
}

/// The conversions of ADR-0020 §3 that #459 left out (#596). Byte arrays are
/// copied both ways, and Java's writes to a byte array argument are copied
/// back (`nextBytes`, `Arrays/fill`); a native byte is a `Byte`. A keyword
/// reaches Java as its text without the colon, namespace included. A Java
/// `long` outside the fixnum range stays a `java.lang.Long` handle that
/// round-trips exactly; arithmetic on it is catchable (#602). The first six
/// lines are the JVM's; the last two are native-only, since the JVM passes a
/// Keyword and its numbers are all longs.
const CONVERSIONS: &str = r#"(ns app.conversions
  (:import (java.math BigInteger) (java.security MessageDigest)
           (java.util Arrays HashMap Random)))

(defn sha [bs] (.digest (MessageDigest/getInstance "SHA-256") bs))
(defn long-of [s] (.longValue (BigInteger. s)))

(def edges ["9223372036854775807" "-9223372036854775808" "4611686018427387904"
            "-4611686018427387904" "4611686018427387903"])

(let [d (sha (.getBytes "abc" "UTF-8"))
      b (byte-array 4)
      c (byte-array 3)]
  (println (count d) (vec (take 4 d)) (count (sha (byte-array 0))))
  (println (Arrays/toString (byte-array [1 -1 0 127 -128])) (Arrays/toString (byte-array 0)))
  (println (vec (Arrays/copyOf (byte-array [5 -6]) 3)) (count (Arrays/copyOf (byte-array [5]) 0)))
  (.nextBytes (Random. 42) b)
  (Arrays/fill c (byte 7))
  (println (vec b) (vec c))
  (println (map #(str (long-of %)) edges))
  (println (map #(str (BigInteger/valueOf (long-of %))) edges)))

(let [m (doto (HashMap.) (.put :a 1) (.put :ns/b 2))]
  (println (.get m "a") (.get m "ns/b") (.get m :a) (.concat "k=" :ns/b))
  (println (map #(number? (long-of %)) edges)
           (try (+ (long-of (first edges)) 1) (catch Exception e (:kind (ex-data e))))))

"#;

/// The native output of [`CONVERSIONS`].
const CONVERSIONS_EXPECTED: &str = "32 [-70 120 22 -65] 32\n[1, -1, 0, 127, -128] []\n\
[5 -6 0] 0\n[53 -99 65 -70] [7 7 7]\n\
(9223372036854775807 -9223372036854775808 4611686018427387904 -4611686018427387904 4611686018427387903)\n\
(9223372036854775807 -9223372036854775808 4611686018427387904 -4611686018427387904 4611686018427387903)\n\
1 2 1 k=ns/b\n(false false false true true) :jvm-unsupported-operation\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn bytes_keywords_and_wide_longs_cross_the_bridge() {
    let dir = scratch("conversions");
    stdout(&build(&dir, CONVERSIONS, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(
            stdout(&run),
            CONVERSIONS_EXPECTED,
            "CLJN_GC_STRESS={stress}"
        );
    }
}

/// Java arrays (#597): `alength`, `aget`, `aset` and the sequence functions on
/// array handles, primitive and of objects; `into-array`, `to-array` and
/// `make-array` build typed Java arrays, so an explicit varargs call works.
/// Arrays stay handles: `aset` writes the Java array itself. The output is the
/// JVM's.
const ARRAYS: &str = r#"(ns app.arrays
  (:import (java.nio.file Paths) (java.util Arrays)))

(let [chars (.toCharArray "abc")
      strs (into-array String ["b" "c"])
      longs (into-array [1 2 3])
      objs (to-array [1 "x" nil])
      empty (make-array String 2)]
  (println (alength chars) (aget chars 1) (vec chars) (seq strs) (count longs) (nth longs 2))
  (aset strs 0 "z")
  (aset empty 1 "q")
  (println (vec strs) (Arrays/toString objs) (Arrays/toString longs) (vec empty) (alength empty))
  (println (str (Paths/get "a" (into-array String ["b" "c"])))
           (Arrays/toString (into-array ["p" "q"])) (seq (to-array [])) (alength (to-array [])))
  (println (reduce + longs) (map int chars) (aset longs 1 7) (vec longs)))
"#;

/// The JVM output of [`ARRAYS`] (Clojure 1.12.5, OpenJDK 21).
const ARRAYS_EXPECTED: &str = "3 b [a b c] (b c) 3 3\n[z c] [1, x, null] [1, 2, 3] [nil q] 2\n\
a/b/c [p, q] nil 0\n6 (97 98 99) 7 [1 7 3]\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn java_arrays_are_built_and_indexed() {
    let dir = scratch("arrays");
    stdout(&build(&dir, ARRAYS, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(stdout(&run), ARRAYS_EXPECTED, "CLJN_GC_STRESS={stress}");
    }
}

/// Without a bridge, to-array uses native Object[] and other Java-specific
/// array builders throw catchable :unsupported.
#[test]
fn to_array_without_the_bridge_uses_native_storage() {
    let dir = scratch("arrays-native");
    let source = "(defn kind [f] (try (f) (catch Exception e [(:kind (ex-data e)) (ex-message e)])))\n\
                  (println (kind #(into-array [\"a\"])))\n\
                  (println (vec (to-array [:a nil])))\n\
                  (println (map first [(kind #(make-array String 1)) (kind #(into-array String []))]))\n";
    stdout(&build(&dir, source, &[]));
    let run = Command::new(dir.join("app")).output().unwrap();
    assert_eq!(
        stdout(&run),
        "[:unsupported into-array não é suportado em código nativo: não há arrays Java]\n\
         [:a nil]\n\
         (:unsupported :unsupported)\n"
    );
}

/// Equality, hashing, identity and ordering of handles (#601): `=` follows
/// `equals`, with Clojure's numeric categories (a `BigInteger` 5 equals 5, a
/// `BigDecimal` ignores its scale); `identical?` is the same Java object; hash
/// keys and set items match `=`; `compare` follows `Comparable`, and a
/// non-comparable object throws ClassCastException. The output is the JVM's.
const HANDLE_EQUALITY: &str = r#"(ns app.handle-equality
  (:import (java.math BigDecimal BigInteger RoundingMode) (java.util List UUID)))

(def u "123e4567-e89b-12d3-a456-426614174000")
(def five 5) ; `=` against a fixnum literal compares immediates natively

(println (= (List/of "a") (List/of "a")) (= (List/of "a") (List/of "b"))
         (= RoundingMode/HALF_UP RoundingMode/HALF_UP)
         (identical? RoundingMode/HALF_UP RoundingMode/HALF_UP)
         (identical? (UUID/fromString u) (UUID/fromString u))
         (= (List/of "a") "a") (not= (UUID/fromString u) (UUID/fromString u)))
(println (count (into #{} [(UUID/fromString u) (UUID/fromString u)]))
         (get {(List/of "a") :v} (List/of "a"))
         (count (into #{} [(BigInteger. "5") (BigInteger. "5") 5]))
         (contains? #{(BigDecimal. "1.5")} (BigDecimal. "1.50")))
(println (= (BigInteger. "5") five) (= five (BigInteger. "5")) (= (BigInteger. "5") 5.0)
         (= (BigDecimal. "1.0") (BigDecimal. "1.00")) (= (BigDecimal. "1") 1)
         (= (BigInteger. "9223372036854775807") (.longValue (BigInteger. "9223372036854775807"))))
(println (compare (BigInteger. "5") (BigInteger. "7")) (compare (BigInteger. "9") 3)
         (compare 3 (BigInteger. "9")) (compare (BigDecimal. "2.50") (BigDecimal. "2.5"))
         (map str (sort [(BigInteger. "3") (BigInteger. "1") (BigInteger. "2")]))
         (try (compare (List/of "a") (List/of "b")) (catch ClassCastException _ :not-comparable)))
"#;

/// The JVM output of [`HANDLE_EQUALITY`] (Clojure 1.12.5, OpenJDK 21).
const HANDLE_EQUALITY_EXPECTED: &str = "true false true true false false false\n1 :v 1 true\n\
true true false true false true\n-1 1 -1 0 (1 2 3) :not-comparable\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn handles_compare_by_java_equality() {
    let dir = scratch("handle-equality");
    stdout(&build(&dir, HANDLE_EQUALITY, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(
            stdout(&run),
            HANDLE_EQUALITY_EXPECTED,
            "CLJN_GC_STRESS={stress}"
        );
    }
}

/// Classes as values (#604): an imported or qualified class name evaluates to
/// its class name symbol, as registered classes do, and the bridge passes such
/// a symbol to Java as its `Class` (`Enum/valueOf`, `EnumSet/noneOf`, a
/// receiver of `.getName`). A `Class` result, and `class` of a handle, come
/// back as the symbol, so they compare equal to the literal. The output is the
/// JVM's.
const CLASS_VALUES: &str = r#"(ns app.class-values
  (:import (java.math RoundingMode) (java.util ArrayList EnumSet)))

(println java.util.Date RoundingMode (.getName RoundingMode) (.getSimpleName java.util.Date))
(println (= (class (ArrayList.)) ArrayList) (= (.getClass (ArrayList.)) java.util.ArrayList)
         (class (ArrayList.)) (= ArrayList RoundingMode))
(println (str (Enum/valueOf RoundingMode "HALF_UP")) (count (EnumSet/noneOf RoundingMode))
         (count (EnumSet/allOf RoundingMode)) (.isInstance ArrayList (ArrayList.))
         (.isEnum RoundingMode) (.getName (.getSuperclass ArrayList)))
"#;

/// The JVM output of [`CLASS_VALUES`] (Clojure 1.12.5, OpenJDK 21).
const CLASS_VALUES_EXPECTED: &str =
    "java.util.Date java.math.RoundingMode java.math.RoundingMode Date\n\
true true java.util.ArrayList false\nHALF_UP 0 8 true true java.util.AbstractList\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn class_names_are_values_that_reach_java_as_classes() {
    let dir = scratch("class-values");
    stdout(&build(&dir, CLASS_VALUES, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(
            stdout(&run),
            CLASS_VALUES_EXPECTED,
            "CLJN_GC_STRESS={stress}"
        );
    }
}

/// Instance fields and `bean` (#603): `(.-f obj)` and `(. obj -f)` read a
/// public field, `(.f obj)` without a method `f` falls back to it as
/// Clojure's Reflector does, `set!` writes it and returns the value, a missing
/// field names its class, a static final field refuses the write, and `bean`
/// of a handle is a native map of its JavaBean properties. The output is the
/// JVM's.
const FIELDS: &str = r#"(ns app.fields
  (:import (java.awt Point) (java.math RoundingMode)))

(let [p (Point. 1 2)]
  (println (.-x p) (. p -y) (.x p))
  (println (set! (.-x p) 10) (set! (. p -y) 20) (.-x p) (.-y p) (str p)))
(println (try (.-z (Point. 1 2)) (catch IllegalArgumentException e (.getMessage e))))
(println (try (set! RoundingMode/UP nil) :set (catch Throwable _ :refused)))
(let [b (bean (Point. 3 4))]
  (println (:x b) (:y b) (:class b) (sort (keys b)) (str (:location b))))
"#;

/// The JVM output of [`FIELDS`] (Clojure 1.12.5, OpenJDK 21).
const FIELDS_EXPECTED: &str = "1 2 1\n10 20 10 20 java.awt.Point[x=10,y=20]\n\
No matching field found: z for class java.awt.Point\n:refused\n\
3.0 4.0 java.awt.Point (:class :location :x :y) java.awt.Point[x=3,y=4]\n";

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with make test-jvm-bridge"]
fn instance_fields_and_beans_of_handles() {
    let dir = scratch("fields");
    stdout(&build(&dir, FIELDS, &["--jvm-interop"]));
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert_eq!(stdout(&run), FIELDS_EXPECTED, "CLJN_GC_STRESS={stress}");
    }
}

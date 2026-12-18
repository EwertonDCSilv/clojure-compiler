//! Native clojure.java.io contracts and explicit JVM differences (issue #232).

use super::{fixture, Expected, Fixture};

/// Portable clojure.java.io program shared with the CLI integration test.
const PORTABLE: &str =
    include_str!("../../../clojure-native-cli/tests/fixtures/clojure_java_io/program.clj");
/// Expected stdout of [`PORTABLE`].
const PORTABLE_STDOUT: &str =
    include_str!("../../../clojure-native-cli/tests/fixtures/clojure_java_io/program.expected.txt");
/// Files [`PORTABLE`] must leave in its work directory.
const FILES: &[(&str, &str)] = &[
    ("work.after/writer.txt", "ação λ"),
    ("work.after/borrowed.txt", "borrowed"),
    ("work.after/unwind.txt", "before-throw"),
    ("work.after/truncate.txt", "new"),
];

/// Appends portable ownership cases and intentional native API boundaries.
pub(super) fn append_to(mut cases: Vec<Fixture>) -> Vec<Fixture> {
    for stress in [false, true] {
        let slug = if stress {
            "portable-gc-stress"
        } else {
            "portable"
        };
        let mut case = io_case(slug, PORTABLE, PORTABLE_STDOUT);
        case.gc_stress = stress;
        case.extra_files = FILES;
        cases.push(case);
    }
    cases.extend([representation(), resource(), options(), native_paths()]);
    cases
}

/// Creates an active native/JVM executable contract with a fixed issue reference.
fn io_case(slug: &'static str, input: &'static str, expected: &'static str) -> Fixture {
    fixture(
        'C',
        "clojure-java-io",
        slug,
        super::leak(format!("c.clojure_java_io.{}", slug.replace('-', "_"))),
        "stdlib/clojure-java-io",
        "active",
        "spec",
        "build-run",
        "equal",
        false,
        "Native paths and writer lifecycle are compared with Clojure/JVM 1.12.5.",
        "https://github.com/EwertonDCSilv/clojure-compiler/issues/232",
        Some("clojure.java.io"),
        input,
        Expected::Stdout(expected),
    )
}

/// Keeps native expectations separate from JVM File, classloader and option behavior.
fn difference(mut case: Fixture, reason: &'static str) -> Fixture {
    case.class = "expected-diff";
    case.oracle = "expected-diff";
    case.reason = reason;
    case
}

/// Records path strings rather than JVM File objects without filesystem effects.
fn representation() -> Fixture {
    difference(io_case("representation", "(ns c.io-representation (:require [clojure.java.io :as io]))\n(println (string? (io/as-file \"path.txt\")))\n", "true\n"),
        "Native as-file returns a path string; the JVM returns java.io.File.")
}

/// Rejects lookup explicitly instead of pretending that a native classpath exists.
fn resource() -> Fixture {
    difference(io_case("resource", r#"(ns c.io-resource (:require [clojure.java.io :as io]))
(println (try (io/resource "cljn-232-missing-resource.txt") :accepted
              (catch Exception e (:kind (ex-data e)))))
(println (try (io/resource "cljn-232-missing-resource.txt" nil) :accepted
              (catch Exception e (:kind (ex-data e)))))
"#, ":unsupported\n:unsupported\n"),
        "Native resource rejects both arities with :unsupported; the JVM performs classloader lookup.")
}

/// Options fail before truncation, unlike JVM append/encoding support.
fn options() -> Fixture {
    let mut case = difference(
        io_case(
            "writer-options",
            r#"(ns c.io-options (:require [clojure.java.io :as io]))
(spit "preserved.txt" "sentinel")
(println (try (with-open [w (io/writer "preserved.txt" :append true)] :accepted)
              (catch Exception e (:kind (ex-data e)))))
(println (slurp "preserved.txt"))
"#,
            ":unsupported\nsentinel\n",
        ),
        "Native writer rejects every option before opening; JVM append is supported.",
    );
    case.extra_files = &[("work.after/preserved.txt", "sentinel")];
    case
}

/// Native tagged paths and structured errors do not have a JVM counterpart.
fn native_paths() -> Fixture {
    let mut case = io_case(
        "native-paths",
        r#"(ns c.io-paths (:require [clojure.java.io :as io] [cljn.io :as native]))
(defn kind-of [f] (try (f) :accepted (catch Exception e (:kind (ex-data e)))))
(println (io/as-file (native/path "native.txt")))
(println (kind-of (fn [] (io/as-file [:cljn-path 42]))))
(println (kind-of (fn [] (io/as-file [:wrong "path"]))))
(println (kind-of (fn [] (io/resource 42))))
(with-open [w (io/writer (native/path "native.txt"))] (binding [*out* w] (print "native")))
(println (slurp "native.txt"))
(let [w (native/string-writer)]
  (println (= w (io/writer w)))
  (binding [*out* (io/writer w)] (print "memory"))
  (println (native/writer-string w))
  (native/close! w))
(let [s (native/byte-output-stream)]
  (println (= s (io/writer s)))
  (native/write-bytes! (io/writer s) (native/bytes [65 0 66]))
  (println (native/bytes->vector (native/output-bytes s)))
  (native/close! s))
"#,
        "native.txt\n:invalid-input\n:invalid-input\n:invalid-input\nnative\ntrue\nmemory\ntrue\n[65 0 66]\n",
    );
    case.oracle = "not-applicable";
    case.reason = "Tagged cljn.io paths and :kind errors are native-only APIs.";
    case.gc_stress = true;
    case.extra_files = &[("work.after/native.txt", "native")];
    case
}

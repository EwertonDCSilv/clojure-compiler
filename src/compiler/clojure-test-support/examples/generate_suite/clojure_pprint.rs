//! Active cases of the native `clojure.pprint` namespace (issue #243).
//!
//! Expected outputs were produced by Clojure/JVM 1.12.5 from the same inputs. The
//! data stays short enough to print on one line, where the JVM layout and the
//! native single-line `pr` form agree.

use super::{fixture, Expected, Fixture};

/// Appends the active `clojure.pprint` cases.
pub(super) fn append_to(mut cases: Vec<Fixture>) -> Vec<Fixture> {
    cases.extend([
        pprint_case("pprint", "(ns c.clojure-pprint-pprint\n  (:require [clojure.pprint :as pp]))\n(defn -main [] (pp/pprint [1 {:a 2} '(3 :x)]) (pp/pprint nil) (println (nil? (pp/pprint #{}))))\n(-main)\n", "[1 {:a 2} (3 :x)]\nnil\n#{}\ntrue\n"),
        pprint_case("simple-dispatch", "(ns c.clojure-pprint-simple-dispatch\n  (:require [clojure.pprint :as pp]))\n(defn -main [] (pp/simple-dispatch :k) (println) (println (nil? (pp/simple-dispatch 1))))\n(-main)\n", ":k\n1true\n"),
        pprint_case("write-stream-nil", "(ns c.clojure-pprint-write-stream-nil\n  (:require [clojure.pprint :as pp]))\n(defn -main [] (println (pp/write {:a [1 2]} :stream nil :length 5 :level 3)) (println (count (pp/write [] :stream nil))))\n(-main)\n", "{:a [1 2]}\n2\n"),
        pprint_case("write-dispatch", "(ns c.clojure-pprint-write-dispatch\n  (:require [clojure.pprint :as pp]))\n(defn -main [] (println (pp/write 3 :stream nil :dispatch (fn [x] (print (* x 2))))) (println (pp/write [1] :stream nil :dispatch pp/simple-dispatch)))\n(-main)\n", "6\n[1]\n"),
        pprint_case("write-stream", "(ns c.clojure-pprint-write-stream\n  (:require [clojure.pprint :as pp]))\n(defn -main [] (println (nil? (pp/write [9] :stream *out*))) (println (nil? (pp/write :d))))\n(-main)\n", "[9]true\n:dtrue\n"),
        pprint_case("pprint-writer", "(ns c.clojure-pprint-pprint-writer\n  (:require [clojure.pprint :as pp]))\n(defn -main [] (println (= \"[:w]\\n\" (with-out-str (pp/pprint [:w] *out*)))) (pp/pprint {:k 1} *out*))\n(-main)\n", "true\n{:k 1}\n"),
    ]);
    cases
}

/// One build-run case of `clojure.pprint/<behavior>` compared with the JVM.
fn pprint_case(behavior: &'static str, input: &'static str, expected: &'static str) -> Fixture {
    let slug = behavior.replace('-', "_");
    fixture(
        'C',
        "clojure-pprint",
        behavior,
        super::leak(format!("c.clojure_pprint.{slug}")),
        "stdlib/clojure-pprint",
        "active",
        "spec",
        "build-run",
        "equal",
        false,
        "The compiler-owned clojure.pprint namespace provides this behavior.",
        "https://github.com/EwertonDCSilv/clojure-compiler/issues/243",
        Some("clojure.pprint"),
        input,
        Expected::Stdout(expected),
    )
}

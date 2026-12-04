//! Active cases of the native `clojure.walk` namespace (issue #262).
//!
//! `walk`, `postwalk` and `prewalk` promote the former pending inventory cases.
//! Expected outputs were produced by Clojure/JVM 1.12.5 from the same inputs; the
//! data avoids sets and records, which native `clojure.walk` treats as leaves.

use super::{fixture, Expected, Fixture};

/// Appends the active `clojure.walk` cases.
pub(super) fn append_to(mut cases: Vec<Fixture>) -> Vec<Fixture> {
    cases.extend([
        walk_case("walk", "(ns c.clojure-walk-walk\n  (:require [clojure.walk :as walk]))\n(defn -main []\n  (println (walk/walk identity identity [1 2]) (walk/walk inc (fn [x] (reduce + x)) [1 2 3]))\n  (println (walk/walk inc identity '(1 2)) (walk/walk inc identity nil)))\n(-main)\n", "[1 2] 9\n(2 3) nil\n"),
        walk_case("postwalk", "(ns c.clojure-walk-postwalk\n  (:require [clojure.walk :as walk]))\n(defn -main []\n  (println (walk/postwalk identity {:a 1}))\n  (println (walk/postwalk (fn [x] (if (integer? x) (inc x) x)) [1 {:a 2 :b [3 '(4 5)]} 6]))\n  (println (walk/postwalk (fn [x] (if (vector? x) (count x) x)) [[1 2] [3 [4 5 6]]]))\n  (println (walk/postwalk identity nil) (walk/postwalk identity []) (walk/postwalk inc 7)))\n(-main)\n", "{:a 1}\n[2 {:a 3, :b [4 (5 6)]} 7]\n2\nnil [] 8\n"),
        walk_case("prewalk", "(ns c.clojure-walk-prewalk\n  (:require [clojure.walk :as walk]))\n(defn -main []\n  (println (walk/prewalk identity {:a 1}))\n  (println (walk/prewalk (fn [x] (if (integer? x) (inc x) x)) {:k [1 2] :m {:n 3}})))\n(-main)\n", "{:a 1}\n{:k [2 3], :m {:n 4}}\n"),
        walk_case("replace-stringify", "(ns c.clojure-walk-replace-stringify\n  (:require [clojure.walk :as walk]))\n(defn -main []\n  (println (walk/postwalk-replace {:a :b 1 100} [:a 1 {:a 1}]))\n  (println (walk/prewalk-replace {[1 2] :pair} [[1 2] [3 4]]))\n  (println (walk/stringify-keys {:a 1 :b {:c 2} \"d\" 3})))\n(-main)\n", "[:b 100 {:b 100}]\n[:pair [3 4]]\n{a 1, b {c 2}, d 3}\n"),
    ]);
    cases
}

/// One build-run case of `clojure.walk/<behavior>` compared with the JVM.
fn walk_case(behavior: &'static str, input: &'static str, expected: &'static str) -> Fixture {
    let slug = behavior.replace('-', "_");
    fixture(
        'C',
        "clojure-walk",
        behavior,
        super::leak(format!("c.clojure_walk.{slug}")),
        "stdlib/clojure-walk",
        "active",
        "spec",
        "build-run",
        "equal",
        true,
        "The compiler-owned clojure.walk namespace walks maps, vectors, lists and seqs; sets and records are leaves natively.",
        "https://github.com/EwertonDCSilv/clojure-compiler/issues/262",
        Some("clojure.walk"),
        input,
        Expected::Stdout(expected),
    )
}

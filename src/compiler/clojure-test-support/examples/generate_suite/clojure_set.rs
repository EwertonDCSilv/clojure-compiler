//! Active cases of the native `clojure.set` namespace (issue #231).
//!
//! Expected outputs were produced by Clojure/JVM 1.12.5 from the same inputs.

use super::{fixture, Expected, Fixture};

/// Appends the active `clojure.set` cases.
pub(super) fn append_to(mut cases: Vec<Fixture>) -> Vec<Fixture> {
    cases.extend([
        set_case("union", "(ns c.clojure-set-union\n  (:require [clojure.set]))\n(defn -main [] (println (clojure.set/union) (clojure.set/union #{1} #{2}) (clojure.set/union nil #{1}) (clojure.set/union nil nil)))\n(-main)\n", "#{} #{1 2} #{1} nil\n"),
        set_case("intersection", "(ns c.clojure-set-intersection\n  (:require [clojure.set]))\n(defn -main [] (println (clojure.set/intersection #{1 2} #{2 3}) (clojure.set/intersection #{1 2 3} #{2 3 4} #{3}) (clojure.set/intersection #{1} nil)))\n(-main)\n", "#{2} #{3} nil\n"),
        set_case("difference", "(ns c.clojure-set-difference\n  (:require [clojure.set]))\n(defn -main [] (println (clojure.set/difference #{1 2} #{2}) (clojure.set/difference #{1 2 3} #{1} #{3}) (clojure.set/difference nil #{1})))\n(-main)\n", "#{1} #{2} nil\n"),
        set_case("subset?", "(ns c.clojure-set-subset\n  (:require [clojure.set]))\n(defn -main [] (println (clojure.set/subset? #{1} #{1 2}) (clojure.set/subset? #{1 3} #{1 2}) (clojure.set/subset? #{} #{})))\n(-main)\n", "true false true\n"),
        set_case("superset?", "(ns c.clojure-set-superset\n  (:require [clojure.set]))\n(defn -main [] (println (clojure.set/superset? #{1 2} #{2}) (clojure.set/superset? #{1} #{1 2})))\n(-main)\n", "true false\n"),
        set_case("map-invert", "(ns c.clojure-set-map-invert\n  (:require [clojure.set]))\n(defn -main [] (println (clojure.set/map-invert {:a 1 :b 2}) (clojure.set/map-invert nil) (get (clojure.set/map-invert {:a 1 :b 1}) 1)))\n(-main)\n", "{1 :a, 2 :b} {} :b\n"),
    ]);
    cases
}

/// One build-run case of `clojure.set/<function>` compared with the JVM.
fn set_case(function: &'static str, input: &'static str, expected: &'static str) -> Fixture {
    let slug = function.replace('?', "_q");
    fixture(
        'C',
        "clojure-set",
        super::leak(slug.clone()),
        super::leak(format!("c.clojure_set.{slug}")),
        "stdlib/clojure-set",
        "active",
        "spec",
        "build-run",
        "equal",
        false,
        "The compiler-owned clojure.set namespace provides this function.",
        "https://github.com/EwertonDCSilv/clojure-compiler/issues/231",
        Some("clojure.set"),
        input,
        Expected::Stdout(expected),
    )
}

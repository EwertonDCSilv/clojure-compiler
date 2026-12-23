;; Tests attached through :test metadata are found by run-tests (#1093).
(ns demo (:require [clojure.test :as t]))

(defn ^{:test (fn [] (t/is (= 1 1)))} prop [] :ok)

(def ^{:test (fn [] (t/is (= 2 3) "failing var test"))} answer 42)

(defmacro defcheck
  "Defines `name` as a fn whose test, in its metadata, asserts `expr`."
  [name expr]
  `(defn ~(vary-meta name assoc :test `(fn [] (t/is ~expr))) [] :checked))

(defcheck macro-check (= :a :a))

(t/deftest plain (t/is true))

(prn (prop) answer (macro-check))
(let [r (t/run-tests 'demo)]
  (prn (select-keys r [:test :pass :fail :error])))

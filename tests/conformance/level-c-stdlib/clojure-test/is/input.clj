(ns user (:require [clojure.test]))
(let [results [(clojure.test/is (= 1 1))
               (clojure.test/is (= 1 2) "differs")
               (clojure.test/is (+ 1 1))]]
  (prn results))

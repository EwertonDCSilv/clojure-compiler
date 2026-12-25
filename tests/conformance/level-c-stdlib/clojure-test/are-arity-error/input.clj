(ns demo.are-arity-test
  (:require [clojure.test :refer [are deftest]]))

(deftest uneven-rows
  (are [x y] (= x y)
    1 1
    2))

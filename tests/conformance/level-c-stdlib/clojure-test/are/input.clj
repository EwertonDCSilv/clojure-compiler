(ns demo.are-test
  (:require [clojure.template :as temp]
            [clojure.test :refer [are deftest is testing run-tests]]))

(deftest arithmetic
  (testing "rows"
    (are [x y]
         (= x y)
      2 (+ 1 1)
      5 (+ 2 2)
      [1 2] (conj [1] 2)
      7 (inc 5))))

(deftest predicates
  (are [p v] (p v)
    nil? nil
    string? 1))

(deftest empty-template
  (is (nil? (are [] true))))

(prn (temp/apply-template '[x y] '(+ x (* y x)) [3 4]))
(prn (temp/apply-template '[x y] '[x {:k y} #{y}] [1 2]))
(prn (temp/apply-template '[x y] '(f x y) [1]))
(prn (temp/do-template [a b] [b a] 1 2 3 4))
(prn (temp/do-template [a b] (+ a b) 1 2 3 4))
(prn (run-tests))

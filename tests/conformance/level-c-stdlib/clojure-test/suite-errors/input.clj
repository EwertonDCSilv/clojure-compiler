(ns demo.errors-test
  (:require [clojure.test :refer [deftest is testing run-tests]]))

(deftest erroring
  (testing "lookup"
    (is (= 1 (throw (ex-info "boom" {:k 1}))) "throws inside")))

(deftest uncaught
  (throw (Exception. "outer" (ex-info "inner" {:depth 2}))))

(deftest wrong-class
  (is (thrown? ArithmeticException (throw (ex-info "other" {})))))

(prn (run-tests))

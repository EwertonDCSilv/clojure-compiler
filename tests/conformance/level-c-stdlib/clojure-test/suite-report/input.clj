(ns demo.report-test
  (:require [clojure.test :as t :refer [deftest deftest- is testing with-test]]))

(deftest passing
  (is (= 4 (+ 2 2)))
  (is (true? true) "with a message")
  (is (thrown? ArithmeticException (/ 1 0)))
  (is (thrown-with-msg? clojure.lang.ExceptionInfo #"bo+m" (throw (ex-info "boom" {}))))
  (is (-> 1 inc pos?))
  (is (when true :ok))
  (is (Math/abs -1)))

(deftest failing
  (testing "arithmetic"
    (testing "nested"
      (is (= 5 (+ 2 2)) "two and two")))
  (is (nil? 1))
  (is (get {:a false} :a))
  (is (thrown? IllegalStateException (+ 1 1))))

(deftest- hidden
  (is (string? "s")))

(with-test
  (defn double-it [x] (* 2 x))
  (is (= 4 (double-it 2))))

(prn (is (= 1 1)) (class (is (thrown? ArithmeticException (/ 1 0)))) (double-it 3))
(let [summary (t/run-tests 'demo.report-test)]
  (prn summary)
  (prn (t/successful? summary) (t/successful? {:test 1 :pass 1 :fail 0 :error 0})))
(t/test-var #'passing)
(prn (t/test-vars [#'passing #'hidden]))
(failing)

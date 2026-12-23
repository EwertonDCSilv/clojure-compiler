(ns user
  (:require [clojure.test :as t :refer [deftest is testing]]))

(def events (atom []))

(defmethod t/report :begin-test-var [m] (swap! events conj :begin-var))
(defmethod t/report :end-test-var [m] (swap! events conj :end-var))
(defmethod t/report :end-test-ns [m] (swap! events conj [:end-ns (ns-name (:ns m))]))

(defmethod t/report :pass [m]
  (t/inc-report-counter :pass)
  (println "pass" (pr-str (:expected m))))

(defmethod t/report :fail [m]
  (t/inc-report-counter :fail)
  (t/with-test-out
    (println "fail at" (:file m) (:line m) "-" (:message m))
    (println "  " (t/testing-contexts-str) "|" (pr-str (:expected m)) "|" (pr-str (:actual m)))))

(defmethod t/report ::checked [m]
  (t/inc-report-counter :checked)
  (println "checked" (:value m) "in" (t/testing-vars-str m)))

(deftest test-a
  (is (= 1 1))
  (testing "outer"
    (testing "inner"
      (is (= 1 2) "numbers differ")))
  (is nil)
  (t/do-report {:type ::checked :value 42 :file "input.clj" :line 99}))

(deftest test-b
  (is (thrown? ArithmeticException (/ 1 0)))
  (is (thrown? ArithmeticException (+ 1 1)))
  (t/do-report {:type :custom :x 1}))

(prn (t/run-tests 'user))
(prn @events)
(prn t/*initial-report-counters*)
(prn (t/testing-contexts-str))
(binding [t/*testing-contexts* (list "b" "a")]
  (prn (t/testing-contexts-str)))
(prn (with-out-str
       (binding [t/*test-out* *out*]
         (t/report {:type :summary :test 1 :pass 2 :fail 0 :error 0}))))
(prn (t/successful? (t/run-tests)))

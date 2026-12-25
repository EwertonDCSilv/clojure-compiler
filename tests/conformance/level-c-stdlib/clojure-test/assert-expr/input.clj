(ns user
  (:require [clojure.test :as t :refer [deftest is testing]]
            [ext.approx]))

(defmethod t/assert-expr 'even-count? [msg form]
  `(let [n# (count ~(second form))]
     (t/do-report {:type (if (even? n#) :pass :fail)
                   :message ~msg :expected '~form :actual n#})))

(deftest approx
  (is (roughly 1.0 1.001))
  (testing "far apart"
    (is (roughly 1.0 1.5) "too far")))

(deftest counts
  (is (even-count? [1 2]))
  (is (even-count? [1 2 3])))

(deftest built-in-forms
  (is (thrown? ArithmeticException (/ 1 0)))
  (is (= 1 2))
  (is nil "always fails"))

(prn (t/run-tests))

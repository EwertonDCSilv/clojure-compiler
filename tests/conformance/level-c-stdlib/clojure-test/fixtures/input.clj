(ns demo.fixtures-test
  (:require [clojure.test :as t :refer [deftest is use-fixtures]]))

(def log (atom []))
(def ^:dynamic *conn* nil)

(defn once-fixture [f] (swap! log conj :once-in) (f) (swap! log conj :once-out))
(defn each-a [f] (swap! log conj :a-in) (binding [*conn* :open] (f)) (swap! log conj :a-out))
(defn each-b [f] (swap! log conj :b-in) (f) (swap! log conj :b-out))

(use-fixtures :once once-fixture)
(use-fixtures :each each-a each-b)

(deftest test-a (swap! log conj :t1) (is (= :open *conn*)))
(deftest test-b (swap! log conj :t2) (is (= 1 1)))

(prn (t/run-tests 'demo.fixtures-test))
(prn @log)
(prn *conn*)
(reset! log [])
(t/test-vars [#'test-b])
(prn @log)
(reset! log [])
(prn ((t/compose-fixtures each-a each-b) (fn [] (swap! log conj :body))) @log)
(prn ((t/join-fixtures []) (fn [] :solo)) ((t/join-fixtures [each-b]) (fn [] :x)))

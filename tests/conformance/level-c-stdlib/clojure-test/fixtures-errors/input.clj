(ns demo.failing-fixtures-test
  (:require [clojure.test :as t :refer [deftest is use-fixtures]]))

(def ^:dynamic *state* :initial)
(defn setup-boom [f] (throw (ex-info "setup failed" {:phase :setup})) (f))
(defn teardown-boom [f] (binding [*state* :inside] (f) (throw (ex-info "teardown failed" {:phase :teardown}))))

(use-fixtures :each teardown-boom)

(deftest guarded (is (= :inside *state*)))

(prn (try (t/run-tests 'demo.failing-fixtures-test) (catch Exception e [:escaped (ex-message e)])))
(prn *state*)
(use-fixtures :each setup-boom)
(prn (try (t/run-tests 'demo.failing-fixtures-test) (catch Exception e [:escaped (ex-message e)])))
(prn (try (use-fixtures :around setup-boom) (catch IllegalArgumentException e (ex-message e))))

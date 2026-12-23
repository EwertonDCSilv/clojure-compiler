;; *ns* is the namespace whose top-level forms are running, as while the JVM
;; loads a file, so (run-tests) without arguments runs it (#1087).
(println "before" (str *ns*))

(ns c.clojure-test.first-ns
  (:require [clojure.test :refer [deftest is]]))

(def loaded-in (ns-name *ns*))
(println "first" (str *ns*) loaded-in)
(deftest first-test (is (= 1 1)))

(ns c.clojure-test.second-ns
  (:require [clojure.test :refer [deftest is run-tests]]))

(println "second" (str *ns*) (ns-name *ns*) (= *ns* (the-ns 'c.clojure-test.second-ns)))
(deftest second-test (is (= 2 2)) (is (= 3 3)))
(prn (select-keys (run-tests) [:test :pass :fail :error]))
(defn -main [] (println "main" (str *ns*)))
(-main)

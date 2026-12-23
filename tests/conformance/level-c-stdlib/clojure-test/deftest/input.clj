(ns user (:require [clojure.test]))
(clojure.test/deftest sample (clojure.test/is true))
(prn (sample) (clojure.test/test-var #'sample))
(prn (clojure.test/run-tests 'user))

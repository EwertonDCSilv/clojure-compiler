(ns user (:require [clojure.test]))
(prn (clojure.test/testing "sample" (clojure.test/is true) :done))
(clojure.test/testing "outer" (clojure.test/testing "inner" (clojure.test/is false)))

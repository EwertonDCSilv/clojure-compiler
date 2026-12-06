(ns c.io-resource (:require [clojure.java.io :as io]))
(println (io/resource "cljn-232-missing-resource.txt"))
(println (if-let [r (io/resource "cljn-409-missing.edn")] (slurp r) :absent))

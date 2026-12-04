(ns c.io-resource (:require [clojure.java.io :as io]))
(println (try (io/resource "cljn-232-missing-resource.txt") :accepted
              (catch Exception e (:kind (ex-data e)))))
(println (try (io/resource "cljn-232-missing-resource.txt" nil) :accepted
              (catch Exception e (:kind (ex-data e)))))

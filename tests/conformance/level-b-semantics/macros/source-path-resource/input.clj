(ns app.main
  (:require [lib.res :refer [read-resource]]))

;; A resource beside the sources is found at build time without
;; --resource-path, as the JVM classpath finds it (#1228).
(def data (read-resource "lib/greeting.edn"))

(println (:greeting data) (:count data))

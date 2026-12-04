(ns b.ns-main
  (:require [lib.tagger :as tagger]))

(defmacro own-ns
  "Expands to the current namespace name through `str`."
  []
  (str *ns*))

(println (tagger/caller-ns))
(println (tagger/without {:a 1 :b 2 :c 3} :a :c))
(println (own-ns))

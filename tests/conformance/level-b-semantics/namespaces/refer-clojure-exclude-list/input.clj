(ns namespaces.refer-clojure-exclude-list
  (:refer-clojure :exclude (update extend)))

;; :refer-clojure options written as lists, with macros and functions that
;; reuse the excluded names, as loom does with extend (#871).

(defmacro update [x] `(inc ~x))
(defn extend [x] [:extended x])
(println (update 41) (extend 1) (clojure.core/update {:a 1} :a inc))

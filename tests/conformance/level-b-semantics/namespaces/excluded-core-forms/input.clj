(ns conformance.excluded-core-forms
  (:require [excluded.lib.forms :as forms]))

;; Core forms that a namespace excludes still work in its code and in the core
;; functions it calls, and its own fn macro does not capture another
;; namespace's fn (#1349).
(println (forms/pairs [[1 2] [3 4]]))
(println (forms/kind String) (forms/kind Long) (forms/kind 1))
(println (forms/sums))
(println (fn? (fn [x] x)) ((fn [x] (inc x)) 1))

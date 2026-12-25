(ns e.top-level-require-cycle
  (:require [cycle.edn :as edn]))

;; cycle.edn loads its optional extension with a top-level require, as
;; fipp.ednize does, and the extension requires cycle.edn back: its ns form has
;; already run, so that require loads nothing and the extension's forms run
;; at the require, between the forms of cycle.edn (#1346).
(println (edn/describe 1) (edn/describe "s") @edn/order)

;; A namespace that defines no macro of its own gets them from another
;; macro's expansion, as macrovich's deftime gives xforms its macros
;; (#1125). The helper defined before the expansion is available to them.
(ns main
  (:require [mv.platform :as macros]))

(defn scale [] 3)

(macros/deftime
  (defmacro twice [x] `(* 2 ~x))
  (defmacro scaled [x] `(* ~(scale) ~x)))

(println (twice 4) (scaled 5))

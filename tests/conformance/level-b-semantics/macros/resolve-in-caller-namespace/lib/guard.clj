(ns lib.guard
  (:require [lib.selectors :as sel]))

;; A macro of another namespace that calls the helper at expansion time.
(defmacro kinds [& selectors]
  (mapv sel/selector-kind selectors))

(defmacro class-here? [s]
  (class? (resolve s)))

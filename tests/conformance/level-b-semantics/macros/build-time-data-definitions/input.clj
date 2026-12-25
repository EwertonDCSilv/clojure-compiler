;; A macro body reads the data definitions of another namespace, as meander
;; reads the `defonce` parser registry of meander.syntax.epsilon (#1113): a
;; `def` of a map, a `defonce` atom that a macro updates at build time, and
;; a `defonce` of the macro's own namespace, which a second `defonce` keeps.
(ns main
  (:require [app.registry :as r]))

(defonce local-count (atom 10))

(defonce local-count (atom 99))

(defmacro table-and-helper [] (pr-str r/table (r/helper)))

(defmacro register [k]
  (r/register! k)
  (let [parsers (:parsers @r/registry)]
    (pr-str (count parsers) (contains? parsers k) (contains? parsers :base))))

(defmacro bump [] (swap! local-count inc))

(println (table-and-helper))
(println (register :extra))
(println (bump) (bump))

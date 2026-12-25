;; A namespace that excludes clojure.core/fn, as schema.core does to define
;; its own fn macro, still defines macros, functions, protocol methods,
;; multimethods and #() literals (#1296).
(ns app.main (:refer-clojure :exclude [fn]))

(defmacro twice [x] `(+ ~x ~x))
(defmacro fn [& body] `(clojure.core/fn ~@body))
(defn add [a b] (+ a b))
(defprotocol Area (area [s]))
(defrecord Sq [n] Area (area [_] (* n n)))
(defmulti shape-name :kind)
(defmethod shape-name :sq [_] "square")

(println (twice 2) (add 1 2) (area (->Sq 3)) (shape-name {:kind :sq}))
(println (map #(* 2 %) [1 2]) ((fn [x] (inc x)) 1))

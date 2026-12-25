(ns conformance.simple-dispatch-multimethod
  (:require [clojure.pprint :as pprint]))

;; clojure.pprint/simple-dispatch is a multimethod on class, so a program
;; prints its own types, as schema.core prints a schema as its explanation
;; with write-out (#1349).
(defrecord Leaf [x])
(defmethod pprint/simple-dispatch Leaf [s]
  (pprint/write-out (list 'leaf (:x s))))

(pprint/pprint (->Leaf 1))
(pprint/pprint [1 "two" :three])

;; prefer-method and get-method on a multimethod taken from a collection.
(doseq [m [pprint/simple-dispatch]]
  (prefer-method m Leaf clojure.lang.IRecord))
(let [m (first [pprint/simple-dispatch])]
  (println (some? (get-method m Leaf)) (some? (get-method m String))))

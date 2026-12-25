;; Functions reached only dynamically must survive core pruning (#662): as a
;; value, through apply, a multimethod, a protocol, a Var, and `resolve` of a
;; symbol computed at run time.
(ns user (:require [clojure.string :as str]))

(defmulti area :shape)
(defmethod area :square [m] (* (:side m) (:side m)))
(defmethod area :default [_] :unknown)

(defprotocol Greet (greet [this]))
(defrecord Person [name] Greet (greet [_] (str "hi " name)))

(defn only-resolved [x] (inc x))
(defn twice [f x] (f (f x)))
(defn call-by-name [s] ((resolve (symbol s)) 41))

(println (area {:shape :square :side 3}) (area {:shape :circle}))
(println (greet (->Person "ana")))
(println (twice inc 1) (apply max [3 9 2]) (map str/upper-case ["a" "b"]))
(println (call-by-name (str "only-" "resolved")))
(println ((var twice) dec 10) (frequencies [1 1 2]))
(println (sort-by - [1 3 2]) ((comp str inc) 1) (mapv #(* % %) [1 2 3]))

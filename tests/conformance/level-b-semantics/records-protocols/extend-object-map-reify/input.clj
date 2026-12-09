(ns b.records-protocols.extend-object-map-reify
  (:require [clojure.string :as str])
  (:import java.util.Map))

;; extend-protocol on java.util.Map and Object, and reify of
;; clojure.lang.IReduceInit, as ring.util.codec uses them.

(defprotocol Encodeable
  (encode [x]))

(defrecord Point [x y])
(defrecord Named [label])

(extend-protocol Encodeable
  String
  (encode [s] (str "s:" s))
  Map
  (encode [m] (str/join "&" (map (fn [[k v]] (str (name k) "=" (encode v))) m)))
  Object
  (encode [x] (encode (str x)))
  nil
  (encode [_] "nil"))

(extend-type Named
  Encodeable
  (encode [n] (str "named:" (:label n))))

;; Specific types win over Object; nil stays separate.
(println (encode "a") (encode 1) (encode :k) (encode [1 2]) (encode nil))
;; Every native map uses Map; a record uses its own implementation, or Map.
(println (encode {:a 1}) (encode (sorted-map :b "x" :a 2)) (encode (hash-map :c nil)))
(println (encode (->Named "n")) (encode (->Point 1 2)))
(println (satisfies? Encodeable 1) (satisfies? Encodeable nil) (satisfies? Encodeable (->Point 1 2)))

;; A protocol whose only implementation is Object.
(defprotocol Describe
  (describe [x] [x prefix]))
(extend-type Object
  Describe
  (describe
    ([x] (describe x "value"))
    ([x prefix] (str prefix ":" (pr-str x)))))
(println (describe 42) (describe "s" "text") (describe {:a [1]}))

;; reify IReduceInit: reduce with an init value calls the reified method, with
;; closures over the enclosing locals.
(defn tokenized [s delim]
  (reify clojure.lang.IReduceInit
    (reduce [_ f init]
      (loop [result init
             parts (str/split s (re-pattern delim))]
        (if (seq parts)
          (recur (f result (first parts)) (rest parts))
          result)))))

(println (reduce conj [] (tokenized "a=1&b=2&c=3" "&")))
(println (reduce (fn [m kv] (let [[k v] (str/split kv #"=")] (assoc m k v)))
                 {}
                 (tokenized "a=1&b=2" "&")))
(println (reduce + 100 (reify clojure.lang.IReduceInit
                         (reduce [this f init] (f (f init 1) 2)))))
(let [self-aware (reify clojure.lang.IReduceInit
                   (reduce [this f init] (f init (some? this))))]
  (println (reduce conj [] self-aware)))

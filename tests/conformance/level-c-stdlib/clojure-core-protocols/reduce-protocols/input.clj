;; clojure.core.protocols (#1133): the reduction and datafy protocols work on
;; native values, and a deftype that extends CollReduce or IKVReduce folds
;; through its own method in reduce, reduce-kv and transduce.
(ns app.core
  (:require [clojure.core.protocols :as p]))

(deftype Countdown [n]
  p/CollReduce
  (coll-reduce [_ f] (reduce f (range n 0 -1)))
  (coll-reduce [_ f init] (reduce f init (range n 0 -1))))

(deftype Pairs [m]
  p/IKVReduce
  (kv-reduce [_ f init] (reduce-kv f init m)))

(deftype Plain [x])

(println (reduce + (Countdown. 4)) (reduce conj [] (Countdown. 3)))
(println (reduce (fn [acc x] (if (= x 2) (reduced acc) (+ acc x))) 0 (Countdown. 5)))
(println (transduce (map inc) + 0 (Countdown. 3)) (into [] (Countdown. 2)))
(println (reduce-kv (fn [acc k v] (conj acc [k v])) [] (Pairs. (sorted-map :a 1 :b 2))))
(println (p/coll-reduce [1 2 3] +) (p/coll-reduce [1 2 3] + 10) (p/coll-reduce nil +))
(println (p/coll-reduce nil + 7) (p/coll-reduce (list 1 2) conj []))
(println (p/kv-reduce {:a 1} (fn [acc k v] (assoc acc v k)) {}) (p/kv-reduce nil + 3))
(println (p/internal-reduce (seq [1 2 3]) + 0) (p/internal-reduce nil + 4))
(println (p/datafy {:a 1}) (p/datafy nil) (p/datafy 3) (p/nav {:a 1} :a 1))
(println (satisfies? p/CollReduce (Countdown. 1)) (satisfies? p/IKVReduce (Pairs. {})))
(println (clojure.core.protocols/coll-reduce (Countdown. 2) + 100))
(println (reduce + 0 (long-array [1 2 3])) (reduce + (object-array [4 5])))

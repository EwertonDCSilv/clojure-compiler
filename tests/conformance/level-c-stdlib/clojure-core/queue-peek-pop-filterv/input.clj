(ns c.clojure-core.queue-peek-pop-filterv
  (:import (clojure.lang PersistentQueue)))

;; Shapes from io.pedestal.interceptor.chain (the interceptor queue and stack) and
;; io.pedestal.http.route.definition.table (filterv).

(defn into-queue [queue values]
  (into (or queue PersistentQueue/EMPTY) values))

(defn drain [queue]
  (loop [q queue
         out []]
    (if-let [x (peek q)]
      (recur (pop q) (conj out x))
      out)))

(let [q (into-queue nil [:a :b :c])
      q2 (into-queue q [:d])]
  (println (drain q) (drain q2) (count q) (count q2) (peek q) (seq (pop q)))
  (println (seq PersistentQueue/EMPTY) (empty? PersistentQueue/EMPTY) (peek PersistentQueue/EMPTY)
           (count (pop PersistentQueue/EMPTY)) (-> q seq boolean) (first q2) (vec (rest q2)))
  (println (reverse (conj (conj (conj PersistentQueue/EMPTY 1) 2) 3))
           (reduce + 0 (into PersistentQueue/EMPTY [1 2 3]))
           (instance? PersistentQueue q) (class q)))

(println (peek [1 2 3]) (pop [1 2 3]) (peek '(1 2 3)) (pop '(1 2 3)) (peek []) (peek nil)
         (pop nil))
(println (try (pop []) (catch IllegalStateException e (.getMessage e)))
         (try (pop '()) (catch IllegalStateException e (.getMessage e))))
(println (filterv odd? [1 2 3 4 5]) (filterv odd? nil) (filterv some? '(1 nil 2))
         (filterv #(= 2 (count %)) {:a 1}))

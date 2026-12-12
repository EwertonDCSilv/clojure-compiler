(ns records-protocols.reify-star)

;; The JVM `reify` macro emits (reify* [interfaces...] methods...).
(defn counting [n]
  (reify* [clojure.lang.IReduceInit]
    (reduce [_ f init]
      (loop [i 0 acc init]
        (if (< i n) (recur (inc i) (f acc i)) acc)))))

(prn (reduce + 0 (counting 5)))
(prn (reduce conj [] (counting 3)))
(prn (reduce (fn [acc x] (str acc x)) "" (counting 4)))

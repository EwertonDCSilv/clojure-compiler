;; Builds a 100 000-item vector with conj and sums it, 50 times.
(println (loop [r 0 acc 0] (if (< r 50) (recur (inc r) (+ acc (reduce + (loop [i 0 v []] (if (< i 100000) (recur (inc i) (conj v i)) v))))) acc)))

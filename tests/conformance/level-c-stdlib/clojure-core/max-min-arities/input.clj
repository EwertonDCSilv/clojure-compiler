(ns c.max-min-arities)

;; One, two and many arguments.
(println (max 7) (min 7) (max 1 2) (min 1 2) (max 2 1) (min 2 1))
(println (max 3 9 -4 12 0) (min 3 9 -4 12 0) (max -5 -1) (min -5 -1))
;; Equal operands and mixed integer/double operands.
(println (max 4 4) (min 4 4) (max 1 2.5) (min 1 2.5) (max 3 2.5) (min 3 2.5))
(println (max 1.5 0.5 2.25) (min 1.5 0.5 2.25))
;; As function values: reduce, apply and map.
(println (reduce max [3 8 1 9 2]) (reduce min [3 8 1 9 2]) (reduce max 100 [3 8]))
(println (apply max [5 1 7]) (apply min 5 [1 7]) (vec (map max [1 5 3] [4 2 6])))
;; In a hot loop, as the Cormen dynamic-programming cases use it.
(defn best [values]
  (loop [i 0 acc -1000000]
    (if (< i (count values))
      (recur (inc i) (max acc (nth values i)))
      acc)))
(println (best (vec (range 1000))) (best [-3 -1 -2]))

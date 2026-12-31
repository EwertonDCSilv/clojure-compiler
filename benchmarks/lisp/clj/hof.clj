;; reduce + over map and filter of (range 100000), 50 times.
(println (loop [r 0 acc 0] (if (< r 50) (recur (inc r) (+ acc (reduce + (map (fn [x] (* x 3)) (filter odd? (range 100000)))))) acc)))

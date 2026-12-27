(let [draws (repeatedly 32 rand)]
  (println (every? #(and (double? %) (<= 0.0 %) (< % 1.0)) draws)))
(println (zero? (rand 0)) (zero? (rand-int 1)) (= :only (rand-nth [:only])))
(let [items (vec (range 32))
      shuffled (shuffle items)]
  (println (vector? shuffled) (= items (vec (sort shuffled)))))
(println (vec (random-sample 0 [1 2])) (vec (random-sample 1 [1 2])))
(println (into [] (random-sample 0) [1 2]) (into [] (random-sample 1) [1 2]))

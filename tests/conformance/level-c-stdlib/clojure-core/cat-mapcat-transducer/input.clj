;; cat and (mapcat f) transducers (#883), with an early stop inside an inner collection.
(prn (into [] cat [[1 2] [3] [] '(4 5)]) (sequence cat [[1] [2 3]]) (transduce cat + [[1 2] [3]]))
(prn (into [] (mapcat (fn [x] [x (* 10 x)])) [1 2]) (sequence (mapcat range) [1 2 3]))
(prn (into [] (comp cat (take 3)) [[1 2] [3 4] [5]]) (transduce (comp (mapcat identity) (take 1)) conj [] [[7 8] [9]]))
(def seen (atom []))
(prn (into [] (comp (mapcat (fn [x] (swap! seen conj x) [x x])) (take 3)) [1 2 3 4]) @seen)
(prn (mapcat (fn [x] [x x]) [1 2]) (mapcat list [1 2] [3 4]))

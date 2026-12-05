(ns c.reduced)
(defn -main []
  (println (reduce (fn [acc x] (if (> x 3) (reduced acc) (+ acc x))) 0 [1 2 3 4 5 6]))
  (println (reduce (fn [acc x] (if (= x :stop) (reduced :early) acc)) :none [:a :stop :b]))
  (println (reduce (fn [a b] (if (> b 2) (reduced (* a 100)) (+ a b))) [1 2 3 4]))
  (println (reduced? (reduced 1)) (reduced? 1) (unreduced (reduced 5)) (unreduced 6))
  (println (reduce-kv (fn [acc k v] (if (= k 1) (reduced (conj acc v)) (conj acc v))) [] [:a :b :c])))
(-main)

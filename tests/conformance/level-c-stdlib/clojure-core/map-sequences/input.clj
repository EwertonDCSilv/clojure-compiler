(ns c.map-sequences)

(defrecord P [a b])

(defn -main []
  (println (seq {:a 1}) (first {:a 1}) (next {:a 1}) (rest {:a 1}) (seq {}) (first {}))
  (println (map identity {:a 1 :b 2}) (butlast {:a 1}) (count (seq (zipmap (range 20) (range 20)))))
  (println (sort (map first (zipmap (range 20) (range 20)))))
  (println (seq (sorted-map :b 2 :a 1)) (first (sorted-map :b 2 :a 1)) (rest (sorted-map :b 2 :a 1)))
  (println (seq (->P 1 2)) (first (->P 1 2)) (map key (->P 1 2)) (map val {:x 9}))
  (let [[k v] (first {:k :v})] (println k v))
  (println (into {} (map (fn [[k v]] [k (inc v)]) {:a 1 :b 2})))
  (println (reduce (fn [acc [_ v]] (+ acc v)) 0 {:a 1 :b 2}))
  (println (filter (fn [[_ v]] (odd? v)) {:a 1 :b 2}) (empty? (->P 1 2)) (vec {:a 1})))
(-main)

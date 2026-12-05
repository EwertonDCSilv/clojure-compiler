(ns c.map-indexed)
(defn -main []
  (println (map-indexed (fn [i x] [i x]) [:a :b :c]) (map-indexed (fn [i x] (* i x)) [5 5 5]))
  (println (map-indexed (fn [i x] [i x]) []) (map-indexed (fn [i x] [i x]) nil) (map-indexed (fn [i m] (assoc m :index i)) [{:k 1} {:k 2}])))
(-main)

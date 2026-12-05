(ns c.map-multiple-collections)
(defn -main []
  (println (map + [1 2 3] [10 20 30]) (map (fn [a b] [a b]) [1 2 3] [:x :y]) (map + [1] []))
  (println (map (fn [a b c] (+ a b c)) [1 2] [10 20] [100 200]) (map (fn [& xs] (count xs)) [1] [2] [3] [4]))
  (println (mapv (fn [a b] (* a b)) [1 2 3] [4 5 6]) (mapv (fn [a b c] [a b c]) [1] [2 3] [4 5]) (map not= [1 2] [1 3])))
(-main)

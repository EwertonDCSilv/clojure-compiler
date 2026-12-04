(ns c.not-eq)
(defn -main []
  (println (not= 1 2) (not= 1 1) (not= :a) (not= 1 1 1) (not= 1 1 2) (not= 1 2 2))
  (println (not= [1 2] [1 2]) (not= nil false) (not= "a" "a") (not= {:a 1} {:a 2}))
  (println (filter (fn [x] (not= x 2)) [1 2 3]) (map (partial not= 2) [1 2 3])))
(-main)

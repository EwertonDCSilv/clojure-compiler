(ns c.partition)
(defn -main [] (println (partition 2 [1 2 3 4 5]) (partition 2 1 [1 2 3]) (partition 3 3 [:p] [1 2 3 4]) (partition 2 [])))
(-main)

(ns c.sort)
(defn -main [] (println (sort [3 1 2]) (sort []) (sort > [1 3 2]) (sort [[2 :b] [1 :z] [1 :a] [0]])))
(-main)

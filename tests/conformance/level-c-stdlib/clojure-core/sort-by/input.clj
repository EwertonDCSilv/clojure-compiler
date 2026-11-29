(ns c.sort-by)
(defn -main [] (println (sort-by count ["ccc" "a" "bb"]) (sort-by first [[2 :x] [1 :y] [2 :a]]) (sort-by identity > [1 3 2])))
(-main)

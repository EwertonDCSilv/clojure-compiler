(ns c.zipmap)
(defn -main [] (println (zipmap [:a :b :c] [1 2]) (zipmap [] [1]) (zipmap [:a :a] [1 2])))
(-main)

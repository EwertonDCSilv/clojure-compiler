(ns c.flatten)
(defn -main [] (println (flatten [1 [2 [3 (list 4)]] [] 5]) (flatten nil) (flatten 5)))
(-main)

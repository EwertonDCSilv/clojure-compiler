(ns c.sequential-q)
(defn -main [] (println (sequential? [1]) (sequential? (list)) (sequential? #{1}) (sequential? nil)))
(-main)

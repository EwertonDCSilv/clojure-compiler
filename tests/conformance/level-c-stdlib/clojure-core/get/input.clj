(ns c.get)
(defn -main [] (println (get {:a 1} :a) (get {:a 1} :b) (get {:a 1} :b 0) (get {:a nil} :a 0) (get nil :a 0) (get [7 8] 1 0) (get [7 8] 2 0) (get #{:s} :s 0) (get #{:s} :t 0)))
(-main)

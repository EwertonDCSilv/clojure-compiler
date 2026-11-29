(ns c.partial)
(defn -main [] (println ((partial + 1) 2) ((partial (fn [a b c] [a b c]) 1 2) 3) ((partial inc) 4)))
(-main)

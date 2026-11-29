(ns c.fnil)
(defn -main [] (println ((fnil inc 0) nil) ((fnil inc 0) 4) ((fnil (fn [a b] [a b]) 1 2) nil nil)))
(-main)

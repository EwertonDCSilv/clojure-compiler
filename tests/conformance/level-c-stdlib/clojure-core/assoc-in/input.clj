(ns c.assoc-in)
(defn -main [] (println (assoc-in {} [:a :b] 1) (assoc-in {:a {:c 2}} [:a :b] 1) (assoc-in [1 [2 3]] [1 0] 9)))
(-main)

(ns c.seq)
(defn -main [] (println (seq [1 2]) (seq []) (seq nil) (seq (list 3)) (seq #{})))
(-main)

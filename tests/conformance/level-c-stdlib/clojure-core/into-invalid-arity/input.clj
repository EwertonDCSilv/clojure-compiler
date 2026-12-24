(ns c.invalid-arity)
(defn -main [] (println (into [] (map inc) [1] [2])))
(-main)

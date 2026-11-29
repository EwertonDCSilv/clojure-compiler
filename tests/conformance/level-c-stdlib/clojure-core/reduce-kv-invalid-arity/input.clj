(ns c.invalid-arity)
(defn -main [] (println (reduce-kv + 0)))
(-main)

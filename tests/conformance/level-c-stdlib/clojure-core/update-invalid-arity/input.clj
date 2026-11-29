(ns c.invalid-arity)
(defn -main [] (println (update {:a 1} :a)))
(-main)

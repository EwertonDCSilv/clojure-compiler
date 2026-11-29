(ns c.invalid-arity)
(defn -main [] (println (get {} :a 1 2)))
(-main)

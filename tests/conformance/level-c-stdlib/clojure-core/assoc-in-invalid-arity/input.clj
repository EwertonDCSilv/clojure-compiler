(ns c.invalid-arity)
(defn -main [] (println (assoc-in {} [:a])))
(-main)

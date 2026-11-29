(ns c.invalid-arity)
(defn -main [] (println (update-in {} [:a])))
(-main)

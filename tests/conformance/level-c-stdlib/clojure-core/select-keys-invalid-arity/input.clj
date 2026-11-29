(ns c.invalid-arity)
(defn -main [] (println (select-keys {:a 1})))
(-main)

(ns c.when-let)
(defn -main [] (println (when-let [x (get {:a 1} :a)] (inc x)) (when-let [x nil] :never) (when-let [[a b] [1 2]] (+ a b))))
(-main)

(ns c.update)
(defn -main [] (println (update {:a 1} :a inc) (update {} :n (fn [x] (if x x :nil))) (update {:a 1} :a (fn [x y z] (+ x y z)) 2 3)))
(-main)

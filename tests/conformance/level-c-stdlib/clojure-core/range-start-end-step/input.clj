(ns c.range-start-end-step)
(defn -main []
  (println (range 2 5) (range 0 10 3) (range 5 2) (range 5 0 -2) (range 3) (count (range 1 1)))
  (println (reduce + (range 1 101)) (range -3 0)))
(-main)

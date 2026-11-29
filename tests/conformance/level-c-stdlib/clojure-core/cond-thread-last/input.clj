(ns c.cond-thread-last)
(defn -main [] (println (cond->> [1 2] true (map inc) true (reduce +)) (cond->> 5 false (- 1))))
(-main)

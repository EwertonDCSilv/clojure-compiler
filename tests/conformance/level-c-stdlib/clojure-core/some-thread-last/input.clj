(ns c.some-thread-last)
(defn -main [] (println (some->> [1 2] (map inc) (reduce +)) (some->> nil (map inc))))
(-main)

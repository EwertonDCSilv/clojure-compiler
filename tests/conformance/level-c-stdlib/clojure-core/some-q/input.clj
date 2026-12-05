(ns c.some-q)
(defn -main []
  (println (some? 1) (some? nil) (some? false) (some? []) (some? ""))
  (println (filter some? [1 nil 2 false nil])))
(-main)

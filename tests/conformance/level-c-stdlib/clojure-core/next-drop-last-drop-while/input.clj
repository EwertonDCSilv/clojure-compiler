(ns c.next-drop-last-drop-while)
(defn -main []
  (println (next [1 2 3]) (next [1]) (next nil) (next '(1 2)))
  (println (drop-last [1 2 3]) (drop-last 2 [1 2 3]) (drop-last 5 [1 2]) (drop-last []))
  (println (drop-while odd? [1 3 4 5]) (drop-while odd? [1 3]) (drop-while odd? nil)))
(-main)

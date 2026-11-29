(ns c.list-star)
(defn -main [] (println (list* nil) (list* [1 2]) (list* 1 [2 3]) (list* 1 2 3 nil)))
(-main)

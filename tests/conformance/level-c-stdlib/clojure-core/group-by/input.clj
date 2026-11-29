(ns c.group-by)
(defn -main [] (println (group-by odd? [1 2 3 4 5]) (group-by count ["a" "bb" "c"]) (group-by identity [])))
(-main)

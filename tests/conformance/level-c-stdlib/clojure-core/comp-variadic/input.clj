(ns c.comp-variadic)
(defn -main [] (println ((comp) 5) ((comp inc) 5) ((comp inc (fn [x] (* x 2))) 5) ((comp inc inc (fn [x] (* x 2)) inc) 5) ((comp (fn [x] [x]) (fn [& xs] (count xs))) 1 2 3 4)))
(-main)

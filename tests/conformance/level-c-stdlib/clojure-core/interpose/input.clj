(ns c.interpose)
(defn -main [] (println (interpose 0 [1 2 3]) (interpose :x []) (interpose :x [1])))
(-main)

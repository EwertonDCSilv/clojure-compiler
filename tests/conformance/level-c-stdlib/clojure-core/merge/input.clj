(ns c.merge)
(defn -main [] (println (merge {:a 1} {:b 2} {:a 3}) (merge) (merge nil {:a 1}) (merge {:a 1} nil)))
(-main)

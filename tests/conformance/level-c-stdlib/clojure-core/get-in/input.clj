(ns c.get-in)
(defn -main [] (println (get-in {:a {:b 1}} [:a :b]) (get-in {:a 1} [:x] :none) (get-in nil [:a])))
(-main)

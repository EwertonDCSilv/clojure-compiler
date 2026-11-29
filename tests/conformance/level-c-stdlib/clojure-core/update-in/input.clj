(ns c.update-in)
(defn -main [] (println (update-in {:a {:b 1}} [:a :b] inc) (update-in {} [:a :b] (fn [x] [x])) (update-in {:a {:b 1}} [:a :b] (fn [x y] (* x y)) 10)))
(-main)

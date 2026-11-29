(ns c.select-keys)
(defn -main [] (println (select-keys {:a 1 :b 2 :c nil} [:a :c :z]) (select-keys nil [:a]) (select-keys {:a 1} [])))
(-main)

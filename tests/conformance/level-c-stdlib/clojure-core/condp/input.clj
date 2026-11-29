(ns c.condp)
(defn -main [] (println (condp = 2 1 :one 2 :two :other) (condp = 9 1 :one :other) (condp > 5 10 :big 3 :small) (condp get :b {:a 1} :>> inc {:b 2} :>> (fn [x] (* x 100)) :none)))
(-main)

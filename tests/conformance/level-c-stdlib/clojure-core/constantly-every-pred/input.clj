(ns c.constantly-every-pred)
(defn -main []
  (println ((constantly 7)) ((constantly 7) 1 2 3) (map (constantly :x) [1 2]))
  (println ((every-pred odd?) 1 3) ((every-pred odd? pos?) 1 -3) ((every-pred odd? pos?)) ((every-pred even?) 2 4 5)))
(-main)

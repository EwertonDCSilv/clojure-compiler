(ns b.destructuring.associative)
(defn handler [{:keys [request] :as context}] [(:uri request) (count context)])
(defn -main []
  (println (handler {:request {:uri "/greet"}}))
  (let [{a :a b :b :or {b 2}} {:a 1}] (println a b)))
(-main)

(ns c.variadic-comparison-calls)
(defn -main []
  (println (< 1 2 3) (< 1 3 2) (<= 1 1 2) (<= 2 1 1) (> 3 2 1) (> 3 1 2) (>= 3 3 1) (>= 1 3 3))
  (println (= 1 1 1) (= 1 1 2) (= [1] [1] [1]) (= "a" "a" "b") (< 1 2 3 4 5) (= 0 0 0 0))
  (println (< 1) (<= 1) (> 1) (>= 1) (= 1) (= nil) (= :a))
  (let [log (atom [])
        v (fn [x] (swap! log conj x) x)]
    (println (< (v 1) (v 3) (v 2) (v 4)) @log)
    (reset! log [])
    (println (= (v :a) (v :b) (v :a)) @log)
    (reset! log [])
    (println (> (v 1)) @log))
  (let [h 9] (println (<= 0 h 23) (<= 0 h 8))))
(-main)

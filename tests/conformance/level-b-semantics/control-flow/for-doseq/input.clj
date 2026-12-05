(ns b.control-flow-for-doseq)

(defn -main []
  (println (for [x [1 2 3]] (* x 10)) (for [x []] x))
  (println (for [x [1 2] y [:a :b]] [x y]))
  (println (for [x (range 6) :when (odd? x)] x) (for [x [1 2 3 4] :while (< x 3)] x))
  (println (for [x [1 2] :let [y (* x 2)] z [y (inc y)]] z))
  (println (for [[k v] {:a 1} :let [s (str k v)]] s) (for [[a b] [[1 2] [3 4]]] (+ a b)))
  (println (doseq [x [1 2]] (print x " ")) (doseq [x []] (print "never")))
  (doseq [x [1 2] y [:p :q] :when (not= y :q)] (println x y))
  (doseq [[k v] {:k 9}] (println k v))
  (println (reduce (fn [acc [k v]] (+ acc v)) 0 {:a 1 :b 2}) (into [] {:z 1})))
(-main)

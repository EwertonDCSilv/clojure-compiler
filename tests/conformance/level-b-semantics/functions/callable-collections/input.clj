(ns b.callable-collections)

(defn -main []
  (println (map :k [{:k 1} {:k 2} {}]) (let [f :k] (f {:k 1})) (let [f :k] (f {} :nf)) (let [f :k] (f nil)))
  (println (group-by :k [{:k 1} {:k 2} {:k 1}]) (sort-by :n [{:n 2} {:n 1}]))
  (println (filter #{1 2} [1 2 3 4]) (map {:a 1 :b 2} [:a :b :c]) (let [m {:a 1}] (m :b :nf)))
  (println (map 'a [{'a 1} {}]) (let [v [10 20]] (map v [1 0])))
  (println (apply :k [{:k 7}]) (apply {:x 1} [:x]) (some #{3} [1 2 3]) (remove #{1} [1 2 1 3]))
  (println (partition-by :k [{:k 1} {:k 1} {:k 2}]) (map (sorted-map :a 1) [:a :z]) (map (sorted-set 1 2) [2 3]))
  (println (let [s #{:x}] [(s :x) (s :y)]) (map (zipmap (range 20) (range 100 120)) [3 19 20])))
(-main)

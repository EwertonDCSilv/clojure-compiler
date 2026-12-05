(ns c.variadic-prims-as-values)
(defn -main []
  (println (apply + 1 [2 3]) (apply + []) (apply * [2 3 4]) (apply - [10 1 2]) (apply - [5]) (reduce + [1 2 3]))
  (println (apply str ["a" 1 :b nil]) (apply str []) (map str [1 2] [3 4]) (apply vector 1 [2 3]) (map vector [1 2] [:a :b]))
  (println (apply list [1 2]) (apply list []) (get (apply hash-map [:a 1 :b 2]) :b) (apply hash-set [1 1 2]))
  (println (apply = [1 1 1]) (apply = [1 2]) (apply < [1 2 3]) (apply < [1 3 2]) (apply > [3 2 1]) (apply <= [1 1 2]) (apply >= [2 2 3])))
(-main)

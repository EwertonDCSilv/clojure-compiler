(ns c.reduce-two-arity)
(defn -main [] (println (reduce + [1 2 3]) (reduce + [7]) (reduce (fn [a b] (str a b)) ["a" "b" "c"])))
(-main)

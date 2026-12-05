(ns b.functions-named-fn-empty-predicates)

(defn -main []
  (let [fact (fn fact [n] (if (zero? n) 1 (* n (fact (dec n)))))
        total (fn walk [acc x] (if (vector? x) (reduce walk acc x) (+ acc x)))]
    (println (fact 5) (reduce total 0 [1 [2 [3 4]] 5]) ((fn named [] :plain))))
  (println (empty [1 2]) (empty {:a 1}) (empty #{1}) (empty '(1 2)) (empty nil) (empty (sorted-map :a 1)))
  (println (set? #{1}) (set? (sorted-set 1)) (set? [1]) (set? nil) (list? '(1 2)) (list? [1]) (list? nil))
  (println ((ns-resolve 'b.functions-named-fn-empty-predicates 'helper) 2) (ns-resolve 'b.functions-named-fn-empty-predicates 'missing)))

(defn helper [x] (* x 10))
(-main)

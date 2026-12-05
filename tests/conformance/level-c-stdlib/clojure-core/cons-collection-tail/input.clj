(ns c.cons-collection-tail)
(defn -main []
  (println (cons 2 [3 4]) (cons 1 []) (cons 1 nil) (cons 0 (sorted-set 2 1)))
  (println (count (cons 2 [3 4])) (rest (cons 2 [3 4])) (nth (cons 2 [3 4]) 2) (= '(2 3 4) (cons 2 [3 4])))
  (println (concat '(1 2) [3 4]) (first (rest (cons :a #{:b})))))
(-main)

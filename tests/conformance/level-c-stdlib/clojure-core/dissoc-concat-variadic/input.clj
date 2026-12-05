(ns c.dissoc-concat-variadic)
(defn -main []
  (println (dissoc {:a 1 :b 2 :c 3} :a :c) (dissoc {:a 1} :a :zz) (dissoc {:a 1}) (dissoc nil :a :b))
  (println (concat [1] [2] [3 4]) (concat '(1) [] [2] nil [3]) (concat) (concat [5])))
(-main)

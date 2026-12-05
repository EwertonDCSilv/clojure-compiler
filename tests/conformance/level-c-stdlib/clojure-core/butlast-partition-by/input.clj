(ns c.butlast-partition-by)

(defn wild? [s] (contains? #{":" "*"} (subs s 0 1)))

(defn -main []
  (println (butlast [1 2 3]) (butlast '(1)) (butlast []) (butlast nil) (butlast #{1}))
  (println (butlast (map inc (range 4))) (count (butlast (range 100))))
  (println (partition-by odd? [1 3 2 4 5]) (partition-by identity [:a :a :b :b :b :c]))
  (println (partition-by odd? []) (partition-by odd? nil) (partition-by (fn [m] (:k m)) [{:k 1} {:k 1}]))
  (let [groups (partition-by wild? ["a" ":id" "*rest" "b" "c"])]
    (println groups (butlast groups) (map count groups))))
(-main)

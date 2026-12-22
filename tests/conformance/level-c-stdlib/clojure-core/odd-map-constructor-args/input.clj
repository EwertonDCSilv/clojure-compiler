(ns c.odd-map-constructor-args)

(defn attempt
  "Calls `f`, returning its result or the class and message of what it throws."
  [f]
  (try (f) (catch Exception e [(.getName (class e)) (ex-message e)])))

(defn -main []
  (println (attempt #(hash-map :a)))
  (println (attempt #(array-map :a 1 :b)))
  (println (attempt #(apply hash-map [:a 1 "x"])))
  (println (attempt #(apply array-map [[1 2]])))
  (println (attempt #(apply hash-map [nil])))
  (println (attempt #(hash-map)) (attempt #(array-map)) (attempt #(hash-map :a nil))
           (attempt #(apply array-map [:a 1 :b 2]))))
(-main)

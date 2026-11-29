(ns c.reduce-kv)
(defn -main [] (println (reduce-kv (fn [acc k v] (conj acc [k v])) [] {:a 1 :b 2}) (reduce-kv (fn [acc i x] (+ acc i x)) 0 [10 20]) (reduce-kv (fn [a k v] (inc a)) 0 nil)))
(-main)

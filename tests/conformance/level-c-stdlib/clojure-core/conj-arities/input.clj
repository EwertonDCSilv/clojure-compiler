(ns c.clojure-core.conj-arities
  (:import (clojure.lang PersistentQueue)))

(println (conj) (conj [1]) (conj nil) (conj [1] 2 3 4) (conj '(1) 2 3) (conj nil 1 2))
(println (conj {:a 1} [:b 2] [:c 3]) (sort (conj #{1} 2 3 2)) (seq (conj PersistentQueue/EMPTY 1 2 3)))
(println (apply conj [0] [1 2 3]) (apply conj [] []) (reduce conj [] '(1 2 3)) (reduce conj '() [1 2 3]))
(let [add conj]
  (println (add) (add [:x]) (add [:x] :y :z) (mapv #(conj % :e) [[1] [2]])))
(println (conj [] (conj [] 1 2) (conj [] 3)))

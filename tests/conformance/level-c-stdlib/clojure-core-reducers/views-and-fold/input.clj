;; clojure.core.reducers: views, early termination, fold and foldcat (#1217).
(ns user
  (:require [clojure.core.reducers :as r]))

(prn (into [] (r/map inc [1 2 3])) (into [] (r/filter even? (range 10))))
(prn (into [] (r/remove odd? [1 2 3 4])) (into [] (r/mapcat (fn [x] [x x]) [1 2])))
(prn (into [] (r/take 3 (range 10))) (into [] (r/drop 7 (range 10))))
(prn (into [] (r/take-while #(< % 4) (range 10))) (into [] (r/take 0 [1 2])))
(prn (into [] (r/flatten [1 [2 [3 4]] [] 5])))
(prn (reduce + (r/map inc (r/filter odd? (range 10)))))
(prn (r/reduce + [1 2 3]) (r/reduce + 10 [1 2 3]) (r/reduce + []))
(prn (r/reduce (fn [acc k v] (+ acc k v)) 0 {1 2 3 4}))
(prn (r/fold + (r/map inc [1 2 3 4])) (r/fold + []) (r/fold + nil))
(prn (r/fold (r/monoid into vector) conj (r/filter even? (range 10))))
(prn (r/fold 2 + + (vec (range 100))))
(prn (r/foldcat (r/map inc [1 2 3])) (r/foldcat []))
(prn (r/fold (r/monoid merge hash-map) (fn [m k v] (assoc m k (inc v))) {:a 1}))
(prn (into [] ((r/map inc) [1 2])))
(let [early (r/take 2 (r/mapcat (fn [x] [x x x]) [1 2 3]))]
  (prn (into [] early) (into [] early)))
(prn (reduce (fn [acc x] (if (> x 2) (reduced acc) (+ acc x))) 0 (r/map identity [1 2 3 4])))
(prn (sort (into #{} (r/map keyword ["a" "b"]))) (count (r/foldcat (r/map inc (range 600)))))
(prn (count ((r/cat vector) [1] [2])) ((r/cat vector)) (r/cat [] [1]) (count (r/cat [1] [2 3])))

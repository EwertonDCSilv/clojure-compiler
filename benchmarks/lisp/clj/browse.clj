;; A small BROWSE: a database of units with property vectors, searched for patterns.
(defn lcg [s] (mod (+ (* s 1103515245) 12345) 2147483648))
(defn units [n]
  (loop [i 0 s 42 acc []]
    (if (< i n)
      (let [props (vec (take 8 (rest (iterate lcg s))))]
        (recur (inc i) (lcg (peek props)) (conj acc {:name i :props (mapv #(mod (quot % 65536) 16) props)})))
      acc)))
(defn matches? [props pattern]
  (some (fn [start] (= pattern (subvec props start (+ start (count pattern)))))
        (range (inc (- (count props) (count pattern))))))
(let [db (units 1000)]
  (println (loop [r 0 acc 0]
             (if (< r 200)
               (recur (inc r) (+ acc (count (filter #(matches? (:props %) [(mod r 16) (mod (* r 3) 16)]) db))))
               acc))))

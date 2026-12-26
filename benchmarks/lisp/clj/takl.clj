;; Gabriel's TAKL: TAK over list lengths instead of integers.
(defn listn [n] (when (pos? n) (cons n (listn (dec n)))))
(defn shorter? [x y] (and (some? y) (or (nil? x) (recur (next x) (next y)))))
(defn mas [x y z]
  (if (not (shorter? y x))
    z
    (mas (mas (next x) y z) (mas (next y) z x) (mas (next z) x y))))
(let [l18 (listn 18) l12 (listn 12) l6 (listn 6)]
  (println (loop [i 0 acc 0] (if (< i 20) (recur (inc i) (+ acc (count (mas l18 l12 l6)))) acc))))

;; The spectral-norm benchmark of the Benchmarks Game, on vectors of doubles.
(defn a [i j] (/ 1.0 (+ (quot (* (+ i j) (+ i j 1)) 2) i 1)))
(defn mul-av [v] (let [n (count v)] (mapv (fn [i] (reduce + (map (fn [j] (* (a i j) (nth v j))) (range n)))) (range n))))
(defn mul-atv [v] (let [n (count v)] (mapv (fn [i] (reduce + (map (fn [j] (* (a j i) (nth v j))) (range n)))) (range n))))
(defn mul-atav [v] (mul-atv (mul-av v)))
(let [n 250
      [u v] (loop [k 0 u (vec (repeat n 1.0)) v nil] (if (< k 10) (let [v (mul-atav u)] (recur (inc k) (mul-atav v) v)) [u v]))
      vbv (reduce + (map * u v)) vv (reduce + (map * v v))]
  (println (format "%.9f" (Math/sqrt (/ vbv vv)))))

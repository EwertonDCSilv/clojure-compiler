;; The binary-trees benchmark of the Benchmarks Game: nil leaves, two-item vectors as nodes.
(defn make [d] (if (zero? d) [nil nil] [(make (dec d)) (make (dec d))]))
(defn check [[l r]] (if (nil? l) 1 (+ 1 (check l) (check r))))
(let [max-depth 16 min-depth 4]
  (println (check (make (inc max-depth))))
  (let [long-lived (make max-depth)]
    (doseq [d (range min-depth (inc max-depth) 2)]
      (let [iters (bit-shift-left 1 (+ (- max-depth d) min-depth))]
        (println iters (loop [i 0 acc 0] (if (< i iters) (recur (inc i) (+ acc (check (make d)))) acc)))))
    (println (check long-lived))))

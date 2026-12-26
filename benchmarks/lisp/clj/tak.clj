;; Takeuchi's TAK of 18 12 6, 40 times.
(defn tak [x y z] (if (not (< y x)) z (tak (tak (dec x) y z) (tak (dec y) z x) (tak (dec z) x y))))
(println (loop [i 0 acc 0] (if (< i 40) (recur (inc i) (+ acc (tak 18 12 6))) acc)))

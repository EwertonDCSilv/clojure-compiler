;; Five million steps that rebuild a two-field record.
(defrecord P [x y])
(defn step [p] (->P (+ (:x p) 1) (+ (:y p) (:x p))))
(println (:y (loop [i 0 p (->P 0 0)] (if (< i 5000000) (recur (inc i) (step p)) p))))

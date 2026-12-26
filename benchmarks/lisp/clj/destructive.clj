;; In-place style updates of a vector: each round rewrites every slot from two others.
(defn round [v]
  (let [n (count v)]
    (persistent!
     (reduce (fn [t i] (assoc! t i (mod (+ (nth t i) (nth t (mod (* i 7) n))) 1000003)))
             (transient v) (range n)))))
(println (reduce + (loop [r 0 v (vec (range 1000))] (if (< r 5000) (recur (inc r) (round v)) v))))

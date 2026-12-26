;; Builds a 100 000-item list with cons and sums it, 100 times.
(defn build [n] (loop [i 0 l ()] (if (< i n) (recur (inc i) (cons i l)) l)))
(defn sum-list [l] (loop [l l acc 0] (if (seq l) (recur (rest l) (+ acc (first l))) acc)))
(println (loop [r 0 acc 0] (if (< r 100) (recur (inc r) (+ acc (sum-list (build 100000)))) acc)))

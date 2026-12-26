;; Fills a 50 000-entry hash map with assoc and reads every key back, 20 times.
(println (loop [r 0 acc 0] (if (< r 20) (recur (inc r) (let [m (loop [i 0 m {}] (if (< i 50000) (recur (inc i) (assoc m i (* 2 i))) m))] (+ acc (loop [i 0 s 0] (if (< i 50000) (recur (inc i) (+ s (get m i))) s))))) acc)))

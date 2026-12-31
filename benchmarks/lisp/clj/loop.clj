;; A 200 million-step loop over longs with bit-and.
(println (loop [i 0 acc 0] (if (< i 200000000) (recur (inc i) (+ acc (bit-and i 7))) acc)))

;; Doubly recursive Fibonacci over doubles.
(defn fibfp [n] (if (< n 2.0) n (+ (fibfp (- n 1.0)) (fibfp (- n 2.0)))))
(println (long (fibfp 32.0)))

;; Doubly recursive Fibonacci of 32 over longs.
(defn fib [n] (if (< n 2) n (+ (fib (- n 1)) (fib (- n 2)))))
(println (fib 32))

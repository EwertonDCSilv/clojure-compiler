(defn fib [a b] (lazy-seq (cons a (fib b (+ a b)))))
(prn (take 8 (fib 0 1)))

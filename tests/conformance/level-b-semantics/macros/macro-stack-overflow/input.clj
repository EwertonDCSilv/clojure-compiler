;; Runaway recursion in a macro body is a StackOverflowError of the expansion,
;; reported at the macro call, instead of a crash of the compiler (#1126).
(defn depth [n] (if (zero? n) 0 (inc (depth (dec n)))))
(defmacro deep [] (depth 100000000))
(println (deep))

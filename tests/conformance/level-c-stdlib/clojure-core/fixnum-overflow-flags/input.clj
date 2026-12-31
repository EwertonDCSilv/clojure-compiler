;; Fixnum overflow checked by the flag of one tagged add, subtract or multiply
;; (#1162): results at the edges of the 63-bit fixnum range, which leave it
;; for a boxed Long, at the edges of the Long range, where the promoting
;; operations give a BigInt, and operands that are not fixnums. The
;; ArithmeticException of a Long overflow is b.arithmetic.numeric_overflow_exceptions.
(defn outcome [f]
  (try (f)
       (catch Exception e [(symbol (.getName (class e))) (ex-message e)])))

(def fix-max 4611686018427387903)
(def fix-min -4611686018427387904)
(def long-max 9223372036854775807)
(def long-min -9223372036854775808)

(defn arith [x y] [(outcome #(+ x y)) (outcome #(- x y)) (outcome #(* x y))])
(defn steps [x] [(inc x) (dec x) (unchecked-inc x)])
(defn promoting [x y] [(+' x y) (-' x y) (*' x y) (inc' x) (dec' x)])
(defn show [xs] (mapv #(vector % (symbol (.getSimpleName (class %)))) xs))

(prn (arith 2 3) (arith -7 5) (arith 0 0) (steps 0) (steps -1))
(prn (show (arith fix-max 1)) (show (arith fix-min 1)) (show (arith fix-max -1)))
(prn (show (arith fix-min -1)) (show (arith fix-max 0)))
(prn (show (steps fix-max)) (show (steps fix-min)) (show (steps (dec fix-max))))
(prn (show (arith 2147483648 2147483648)) (show (arith 3037000499 3037000499)))
(prn (show (arith -2147483648 2147483648)) (show (arith 2147483647 -2147483649)))
(prn (show [(* fix-max 2) (* fix-min 2) (* fix-min -1) (* 2305843009213693952 2)]))
(prn (show [(* 2305843009213693952 -2) (* 2305843009213693951 2) (* -1 fix-min)]))
(prn (show (arith long-max 0)) (show (arith long-min 0)) (show (steps (dec long-max))))
(prn (unchecked-inc long-max))

(prn (show (promoting 2 3)) (show (promoting fix-max 1)) (show (promoting fix-min 1)))
(prn (show (promoting long-max 1)) (show (promoting long-min 1)) (show (promoting long-max long-max)))
(prn (show (promoting fix-max fix-max)) (show (promoting fix-min fix-min)) (show (promoting -1 fix-min)))

;; operands that are not fixnums take the runtime path
(prn (arith 1.5 2) (arith 2 0.5) (arith 3N 4) (arith (byte 3) 4) (steps 2.5) (steps 3N))
(prn (promoting 1.5 2) (promoting 3N 4) (promoting (byte 3) 4))
(prn (outcome #(+ 1 "a")) (outcome #(* nil 2)) (outcome #(inc :k)) (outcome #(+' 1 "a")))
(prn (+ 1 2 3 fix-max) (* 2 3 4) (- 10 1 2 3) (- 5) (- fix-min) (*' fix-max fix-max 2))

;; a counted loop over fixnums, the shape of the lisp-bench loop and fib cases
(prn (loop [i 0 acc 0] (if (< i 100000) (recur (inc i) (+ acc (* i 3) (- i))) acc)))
(defn fib [n] (if (< n 2) n (+ (fib (- n 1)) (fib (- n 2)))))
(prn (fib 20) (loop [i 0 acc 1] (if (< i 70) (recur (inc i) (*' acc 3)) acc)))

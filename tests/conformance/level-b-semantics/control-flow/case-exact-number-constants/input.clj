;; case dispatches on ratio, BigInt and BigDecimal constants as the numbers
;; they read as (#1251): 2/4 is 1/2, 4/2 is 2, and 1N in the int range joins
;; an int table. areduce steps with unchecked-inc-int, which wraps at the int
;; range and rejects a long beyond it.
(defn exact [x]
  (case x 2/4 :half 1N :one 2.50M :dec 1e3M :k 12345678901234567890N :big :none))

(prn (map exact [1/2 1 1N 2.5M 2.50M 1E+3M 12345678901234567890N 7]))

(defn small [x] (case x 1N :one 4/2 :two :none))

(prn (map small [1 1N 2 2N 3]))
(prn (areduce (long-array [1 2 3]) i acc 0 (+ acc (* i 10)))
     (vec (amap (long-array [1 2 3]) i r (* 2 (aget r i)))))
(prn (unchecked-inc-int 1) (unchecked-inc-int 2147483647) (unchecked-inc-int 1.5)
     (try (unchecked-inc-int 3000000000)
          (catch ArithmeticException e (.getMessage e))))

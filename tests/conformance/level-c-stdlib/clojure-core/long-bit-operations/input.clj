;; 64-bit Long bit operations and integer coercions (#890).
(defn outcome [f]
  (try (f)
       (catch Exception e [(symbol (.getName (class e))) (ex-message e)])))

(def min-long -9223372036854775808)
(def max-long 9223372036854775807)

;; bit operations on the full Long range
(prn (bit-or 1 2 4) (bit-xor 1 2 4) (bit-and-not 255 1 2) (bit-not 0))
(prn (bit-xor min-long -1) (bit-or min-long 1) (bit-and min-long -1))
(prn (bit-not min-long) (bit-not max-long) (bit-and-not -1 max-long))
(prn (bit-or 4611686018427387904 1) (bit-xor 4611686018427387903 -1))
(prn (bit-or (byte -1) 0) (bit-xor (byte 3) 5))

;; shifts: Java keeps the low six bits of the distance
(let [n 64]
  (prn (bit-shift-left 1 62) (bit-shift-left 1 63) (bit-shift-left 1 n)
       (bit-shift-left 1 (inc n)) (bit-shift-left 1 -1)))
(prn (bit-shift-right min-long 63) (bit-shift-right min-long 1)
     (bit-shift-right -1 0) (bit-shift-right max-long 62))
(prn (unsigned-bit-shift-right -1 1) (unsigned-bit-shift-right -1 0)
     (unsigned-bit-shift-right min-long 63) (unsigned-bit-shift-right -1 64))
(prn (bit-shift-left (byte 1) (byte 3)) (bit-shift-left -1 63))

;; single bits
(prn (bit-test min-long 63) (bit-test max-long 63) (bit-test 1 64) (bit-test (byte 1) 0))
(prn (bit-set 0 63) (bit-clear -1 63) (bit-flip 0 62) (bit-flip min-long 63))
(prn (map #(bit-test 5 %) (range 4)))
(prn (reduce bit-or 0 [1 2 4 8]) (apply bit-xor [7 1 2]))
(prn (= max-long (bit-shift-right (bit-shift-left max-long 1) 1)))

;; non-integer operands
(prn (outcome #(bit-or 1.0 2)) (outcome #(bit-shift-left 1 2.0)))
(prn (outcome #(bit-not 1.5)) (outcome #(bit-or min-long 1N)))

;; checked coercions
(prn (long max-long) (long min-long) (long 4611686018427387904N) (long \a))
(prn (long 3.9) (long -3.9) (long 9.2e18) (long ##NaN) (long 7/2) (long -7/2) (long 3.9M))
(prn (outcome #(long 1e19)) (outcome #(long (- 1e19))) (outcome #(long 9.3e18)))
(prn (outcome #(long ##Inf)) (outcome #(long 9223372036854775808N)))
(prn (int 2147483647) (int -2147483648) (int \a) (int 3.9) (int 7/2) (int ##NaN))
(prn (outcome #(int 2147483648)) (outcome #(int min-long)) (outcome #(int 4294967297N)))
(prn (class (long max-long)) (class (long 5)) (class (bit-shift-left 1 63)))

;; unchecked coercions
(prn (unchecked-long 18446744073709551617N) (unchecked-long 9223372036854775808N)
     (unchecked-long 1e19) (unchecked-long (- 1e19)) (unchecked-long ##NaN))
(prn (unchecked-long 7/2) (unchecked-long 3.9M) (unchecked-long 1e100M) (unchecked-long max-long))
(prn (unchecked-int 3000000000) (unchecked-int max-long) (unchecked-int min-long)
     (unchecked-int 4294967297N) (unchecked-int -2147483649))
(prn (unchecked-int 3.7e9) (unchecked-int ##Inf) (unchecked-int ##NaN) (unchecked-int -7/2)
     (unchecked-int \a) (unchecked-int 1e100M) (unchecked-int (byte -3)))
(prn (map long [1 2.5 \b]) (map unchecked-int [1 2.5]))

;; a boxed Long returned by `long` stays rooted across allocation
(defn near-max [] 9223372036854775000)
(let [x (long (near-max))
      ys (mapv str (range 200))]
  (prn (+ x (count ys)) (unchecked-long (near-max)) (count ys)))

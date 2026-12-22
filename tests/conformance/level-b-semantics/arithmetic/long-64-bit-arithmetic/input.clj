(ns b.long-64-bit-arithmetic)

;; Each probe returns its value, or the class and message of what it throws.
(defmacro probe [expr]
  `(try ~expr
        (catch ArithmeticException e# [:arithmetic (.getMessage e#)])
        (catch NumberFormatException e# [:number-format (.getMessage e#)])))

(def fix-max 4611686018427387903)
(def fix-min -4611686018427387904)

;; The fixnum edge now continues into boxed Longs, as on the JVM.
(println (probe (+ fix-max 1)) (probe (- fix-min 1)) (probe (inc fix-max)) (probe (dec fix-min)))
(println (probe (* fix-max 2)) (probe (* fix-min 2)) (probe (+ fix-max fix-max)) (probe (- 0 fix-min)))
(println (probe (- (+ fix-max 1) 1)) (probe (+ (inc fix-max) fix-min)) (probe (* (+ fix-max 1) -1)))

;; Overflow beyond 64 bits throws ArithmeticException.
(println (probe (inc Long/MAX_VALUE)) (probe (dec Long/MIN_VALUE)) (probe (+ Long/MAX_VALUE 1))
         (probe (- Long/MIN_VALUE 1)) (probe (* Long/MAX_VALUE 2)) (probe (- Long/MIN_VALUE)))
(println (probe (* 4611686018427387904 2)) (probe (* -4611686018427387904 2)))

;; Division family with boxed operands.
(println (probe (quot Long/MAX_VALUE 2)) (probe (quot Long/MIN_VALUE -1)) (probe (quot Long/MIN_VALUE 3)))
(println (probe (mod Long/MIN_VALUE 7)) (probe (mod Long/MAX_VALUE -7)) (probe (mod Long/MIN_VALUE -1)))
(println (probe (rem Long/MIN_VALUE 7)) (probe (rem Long/MAX_VALUE -7)) (probe (rem -7 2)) (probe (rem 7 -2)))
(println (probe (/ 9223372036854775806 2)) (float? (/ Long/MAX_VALUE 2.0)))
(println (probe (abs Long/MIN_VALUE)) (probe (abs -9223372036854775807)) (probe (abs -3)) (probe (abs 2.5)))

;; Comparisons and predicates.
(println (< fix-max (inc fix-max)) (> Long/MIN_VALUE Long/MAX_VALUE) (<= Long/MIN_VALUE fix-min)
         (>= Long/MAX_VALUE Long/MAX_VALUE) (< 1.5 Long/MAX_VALUE) (== Long/MAX_VALUE 9.223372036854775807E18))
(println (== (inc fix-max) 4611686018427387904) (max Long/MAX_VALUE 1) (min Long/MIN_VALUE 1)
         (max Long/MAX_VALUE 1.0) (min 3 (inc fix-max)))
(println (zero? Long/MIN_VALUE) (pos? Long/MAX_VALUE) (neg? Long/MIN_VALUE) (pos? Long/MIN_VALUE)
         (even? Long/MIN_VALUE) (odd? Long/MAX_VALUE) (even? (inc fix-max)))

;; Mixed with doubles.
(println (float? (+ Long/MAX_VALUE 0.5)) (< 9.2E18 (+ Long/MAX_VALUE 0.5) 9.3E18)
         (= (* Long/MIN_VALUE 1.0) (double Long/MIN_VALUE) -9.223372036854775808E18))

;; Parsing and formatting across the whole 64-bit range.
(println (probe (Long/parseLong "9223372036854775807")) (probe (Long/parseLong "-9223372036854775808"))
         (probe (Long/parseLong "9223372036854775808")) (probe (Long/parseLong "-9223372036854775809")))
(println (parse-long "4611686018427387904") (parse-long "-9223372036854775808")
         (parse-long "9223372036854775808") (parse-long "x"))
(println (format "%x %o %X" Long/MIN_VALUE Long/MAX_VALUE 4611686018427387904))
(println (format "%d %x" -4611686018427387905 -4611686018427387905))

;; A loop that crosses the fixnum edge keeps counting.
(println (loop [i (- fix-max 2) n 0] (if (< n 5) (recur (inc i) (inc n)) i)))
(println (reduce + [fix-max fix-max 1]))

;; Direct calls with fixnum arguments, which --ir-opt safe specializes, still box.
(defn add2 [a b] (+ a b))
(defn square [x] (* x x))
(defn modulo [a b] (mod a b))
(defn count-to [n] (loop [i (- n 3)] (if (< i n) (recur (inc i)) i)))
(println (add2 4611686018427387903 1) (square 3037000499) (probe (square 3037000500))
         (modulo 4611686018427387903 7) (count-to 4611686018427387905))

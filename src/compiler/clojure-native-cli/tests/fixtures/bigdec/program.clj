;; #914: java.math.BigDecimal, bigdec and arithmetic with a scale. BigDecimal
;; literals are not read natively yet (#15), so decimals come from bigdec.
(defn d [s] (bigdec s))
(defn format-error [f] (try (f) (catch NumberFormatException e (ex-message e))))
(defn arith-error [f] (try (f) (catch ArithmeticException e (ex-message e))))
;; Parsing: sign, point, exponent and the JVM's NumberFormatException messages.
(prn (d "1.5") (d "-0.000") (d "1.") (d ".5") (d "+1.50e-3") (d "1E+3") (d "123.456E5") (d "00012.3400"))
(prn (map #(format-error (fn [] (d %))) ["abc" "" "1.2.3" "1e" "+" "1e5x" " 1" "-" "." "1_0" "1e+" "1e00000000001"]))
;; Coercions: doubles through Double.toString, integers at scale 0, Ratios exactly.
(prn (map bigdec [1e10 1.5 0.001 1.0E-4 123456.0 1.0E7 9999999.0 -0.0 0.1 1e-300 (/ 1.0 3) -2.5e-7]))
(prn (format-error #(bigdec Double/NaN)) (format-error #(bigdec Double/NEGATIVE_INFINITY)))
(prn (bigdec 5) (bigdec (bigint "12345678901234567890")) (bigdec (biginteger 7)) (bigdec (/ 1 4))
     (bigdec (/ -7 8)) (arith-error #(bigdec (/ 1 3))) (let [x (d "2.0")] (identical? x (bigdec x))))
;; Arithmetic with the JVM's scale rules: + and - at the larger scale, * at the sum.
(prn (+ (d "1.5") 1) (+ (d "1.50") (d "2.5")) (- (d "1.5")) (- (d "1E3") 1) (* (d "1.5") (d "2.50"))
     (* (d "1E+3") (d "1E+2")) (inc (d "1.5")) (dec (d "0.5")) (+ (/ 1 4) (d "1")) (* (d "0.5") (/ 3 4))
     (- (d "0.10") (d "0.1")) (+ (d "-2") (d "2.000")))
(prn (map class [(+ (d "1.5") 1) (+ (d "1.5") 1.0) (* (d "2") (/ 1 2)) (+ (d "1") (bigint 1)) (- (d "1"))]))
(prn (+ (d "1.5") 1.0) (= (* (d "0.1") 3.0) (* 0.1 3.0)) (arith-error #(+ (/ 1 3) (d "1")))
     (arith-error #(< (/ 1 3) (d "1"))))
;; Exact division with the preferred scale; with-precision is #915.
(prn (/ (d "1") 4) (/ (d "1.00") 4) (/ (d "0") (d "2.5")) (/ (d "1") (d "0.5")) (/ (d "2.50") (d "0.5"))
     (/ 1 (d "8")) (/ (d "-3") (/ 1 2)) (/ (d "1E+3") (d "1E+1")) (/ (d "12.0") (d "0.04")))
(prn (arith-error #(/ (d "1") 0)) (arith-error #(/ (d "1") 3)) (arith-error #(/ (/ 1 3) (d "0")))
     (arith-error #(/ (d "1") (d "0.00"))) (arith-error #(/ 1 (d "3"))))
;; Equality, ==, comparison and ordering.
(prn (= (d "1.0") (d "1.00")) (= (d "1") 1) (== (d "1") 1) (== (d "1") 1.0) (= (d "0.5") (/ 1 2))
     (== (d "0.5") (/ 1 2)) (= (d "1.5") 1.5) (not= (d "1.5") (d "1.6")) (== (d "2") (bigint 2) 2.0))
(prn (compare (d "1.5") (d "1.50")) (compare (d "1") 2) (compare (d "1") 0.5) (compare (d "-3") (/ -5 2))
     (sort [2 (d "1.5") (/ 1 2) 0.75 (d "-1E+2")]) (max (d "1") 2) (min (d "1.5") 3))
(prn (zero? (d "0.00")) (zero? (d "0E+5")) (pos? (d "1")) (neg? (d "-0.1")) (abs (d "-1.5"))
     (< (d "1E-1000") (d "1E-999")) (> (d "1E+30") (bigint "999999999999999999999999999999"))
     (< (d "-1E+30") (d "-1E+29")) (<= (d "5E-1") (d "0.50")))
;; Large magnitudes and scientific notation.
(prn (* (d "123456789012345678901234567890.123") (d "-1000.5")) (+ (d "1E+20") (d "1E-20"))
     (str (d "1E-7")) (str (d "0.0000001")) (d "0.001") (d "1.0E-6") (d "-0E+3") (d "-12345E-10"))
;; Predicates, classes and conversions.
(prn (decimal? (d "1")) (decimal? 1.0) (float? (d "1")) (rational? (d "1")) (integer? (d "1"))
     (number? (d "1")) (class (d "1")) (instance? Number (d "1")) (instance? java.math.BigDecimal (d "1"))
     (instance? Comparable (d "1")) (type (d "2")))
(prn (double (d "2.5")) (== (double (d "0.1")) 0.1) (double (d "-1E+2")) (bigint (d "1.9")) (bigint (d "-1.9"))
     (biginteger (d "-2.9")) (bigint (d "1E+3")) (class (biginteger (d "2.5"))) (bigint (d "0.001")))
;; Printing and collection keys.
(prn (str (d "1.5")) (pr-str [(d "1.5") (d "-2E+5")]) (format "%s" (d "1.5")) [(d "0.10")])
(println (d "1.5") {:k (d "2.50")} [(d "-0.5")])
(prn (get {(d "1.0") :a} (d "1.00")) (contains? #{(d "1")} 1)
     (count (set [(d "1") (d "1.0") (d "1.00") (d "0.0") (d "0") (d "1E+1") (d "10")]))
     (get (zipmap (map bigdec (range 100)) (range)) (d "42.000")))
(prn (try (bigdec nil) (catch NullPointerException e (ex-message e)))
     (try (bigdec :a) (catch IllegalArgumentException e (ex-message e))))

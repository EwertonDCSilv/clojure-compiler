;; Division by zero with a double operand (#1473), as on the JVM: when an
;; operand is statically a double (a literal, or arithmetic over one), the
;; quotient follows IEEE 754 (##Inf, ##-Inf, ##NaN); when both operands are
;; values of unknown type, a zero divisor throws the catchable
;; ArithmeticException "Divide by zero", unless an operand is NaN.
(defmacro checked [form]
  `(try ~form
        (catch ArithmeticException e# [:arithmetic (.getMessage e#)])
        (catch ClassCastException _# :class-cast)))
(defn quotient [x y] (checked (/ x y)))
(defn scaled [x y] [(/ (* x 1.0) y) (/ x (* y 1.0)) (/ (+ x 0.5) y) (/ (inc (* 2.0 x)) y)])
(defn countdown [x n]
  (loop [i n acc []]
    (if (neg? i) acc (recur (dec i) (conj acc (/ x (* i 1.0)))))))
(defn guarded [x] (try (/ x 0.0) (catch Exception _ :caught)))

(println (/ 0.0 0.0) (/ 1.0 0.0) (/ -1.0 0.0) (/ 1 0.0) (/ 1.0 0) (/ 0 0.0))
(println (/ 1.0 -0.0) (/ -1.0 -0.0) (/ ##Inf 0.0) (/ ##NaN 0) (/ 1/2 0.0) (/ 2M 0.0))
(println (scaled 1 0) (scaled -2 0.0) (scaled 0 0) (scaled 1/3 0.0))
(println (countdown 1.0 2) (countdown -1 1))
(println (guarded 1) (guarded -2.5) (guarded 0) (guarded 3/4))
(println (/ 1.0 (identity 0)) (/ (identity 0) 0.0) (Double/isNaN (/ 0.0 0)) (= ##Inf (/ 5 0.0)))
(println (quotient 1.0 0) (quotient 1.0 0.0) (quotient 0 -0.0) (quotient 1 0) (quotient 3/4 0))
(println (quotient ##NaN 0) (quotient 1 ##NaN) (quotient 0 ##NaN) (quotient 2.0 4))
(println (checked (apply / [1.0 0.0])) (checked (reduce / 1.0 [2 0])) (checked (apply / [0 0.0])))
(println (checked (let [a (identity 1.0)] (/ a 0))) (checked (/ 1 0)) (checked (/ 3/4 0)))
(println (quotient :k 0) (quotient :k 0.0) (checked (/ :k 0.0)) (quotient 1.0 :k))

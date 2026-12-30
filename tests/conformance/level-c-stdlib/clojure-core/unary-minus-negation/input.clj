;; (- x) negates x as the JVM's Numbers.minus(x) (#1506): a double flips
;; its sign, so (- 0.0) is -0.0; the exact numbers keep their type.
(defn negate [x] (- x))

(defn negated-local [x]
  (let [y (* x -0.0)]
    (- y)))

(defn negated-loop [n]
  (loop [d 0.0 k 0]
    (if (< k n)
      (recur (* d 2.0) (inc k))
      [(- d) (- (- d))])))

(defn thrown [f x]
  (try
    (f x)
    (catch ArithmeticException e [:arithmetic (.getMessage e)])
    (catch ClassCastException _ :class-cast)
    (catch NullPointerException _ :null-pointer)))

(prn [(- 0.0) (- -0.0) (- ##NaN) (- ##Inf) (- ##-Inf)])
(prn (mapv negate [0.0 -0.0 1.5 -2.5 ##NaN ##Inf ##-Inf]))
(prn [(negated-local 3) (negated-local -3) (negated-local 2.0)])
(prn [(negated-loop 0) (negated-loop 3)])
(prn (mapv - [0.0 -0.0 7 -7 1/2 2M 2.50M (bigint 3)]))
(prn (mapv negate [5 -5 0 Long/MAX_VALUE (inc Long/MIN_VALUE)]))
(prn [(negate 1/2) (negate -3/4) (negate 2M) (negate 2.50M) (negate -0.0M)])
(prn [(negate (bigint 3)) (class (negate (bigint 3))) (class (negate 2.50M))])
(prn [(thrown negate Long/MIN_VALUE) (thrown negate "a") (thrown negate nil)])
(prn [(= 0.0 (- 0.0)) (== 0.0 (- 0.0))])
(prn (str (- 0.0) " " (negate 0.0) " " (- (* 1 0.0))))

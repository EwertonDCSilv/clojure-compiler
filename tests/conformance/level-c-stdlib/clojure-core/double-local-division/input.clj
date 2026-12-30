;; A let or loop local bound to a double is a primitive double, as the JVM's
;; compiler infers it (#1508): `/` with such a local divides in IEEE 754, so
;; a zero divisor gives an infinity or NaN; a local of unknown type throws.
(defn divide-by-zero [f x]
  (try
    (f x)
    (catch ArithmeticException e [:arithmetic (.getMessage e)])))

(defn scaled [x] (let [d (* x 1.0)] (/ d 0)))
(defn doubled [n] (loop [d 1.0 k 0] (if (< k n) (recur (* d 2.0) (inc k)) (/ d 0))))
(defn identity-local [x] (let [a (identity x)] (/ a 0)))
(defn literal-local [_] (let [d 1.0] (/ d 0)))
(defn chained [x] (let [d (* x 2.0) e (+ d 1) f (inc e) g (- f)] [(/ e 0) (/ f 0) (/ g 0)]))
(defn zero-divisor [x] (let [z 0.0] [(/ x z) (/ 0 z) (/ (- x) z)]))
(defn boxed-recur [n] (loop [d 1.0 k 0] (if (< k n) (recur (identity d) (inc k)) (/ d 0))))
(defn mixed-recur [n] (loop [d 1.0 k 0] (if (< k n) (recur k (inc k)) (/ d 0))))
(defn let-in-loop [n] (loop [d 1.0] (let [e (* d 3.0)] (if (> e n) (/ e 0) (recur e)))))
(defn inner-fixnum [n] (loop [d 1.0 k 0] (if (< k n) (recur (+ d k) (inc k)) [(/ d 0) (/ k 0.0)])))
(defn shadowed [x] (let [d 2.0] (let [d (identity x)] (/ d 0))))

(prn (divide-by-zero scaled 3) (divide-by-zero scaled -3) (divide-by-zero scaled 0))
(prn (divide-by-zero doubled 0) (divide-by-zero doubled 3))
(prn (divide-by-zero identity-local 1.0) (divide-by-zero identity-local 1))
(prn (divide-by-zero literal-local nil))
(prn (divide-by-zero chained 1) (divide-by-zero chained -1))
(prn (divide-by-zero zero-divisor 2) (divide-by-zero zero-divisor 2.5))
(prn (divide-by-zero boxed-recur 0) (divide-by-zero boxed-recur 2))
(prn (divide-by-zero mixed-recur 0) (divide-by-zero mixed-recur 2))
(prn (divide-by-zero let-in-loop 10))
(prn (divide-by-zero inner-fixnum 3))
(prn (divide-by-zero shadowed 2.0))
(prn (let [d 2.0] (/ d 4)) (let [d (* 3 1.0)] (/ d 2)) (loop [d 1.5 k 0] (if (< k 1) (recur (* d 2) (inc k)) (/ d 3))))

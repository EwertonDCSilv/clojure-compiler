;; Doubles that stay unboxed inside a function (#1488): arithmetic and
;; comparison on doubles, loops over them, mixed operands, and the values
;; that leave the function keep the JVM results.
(defn poly [x] (+ (* 2.0 x x) (* -3.0 x) 1.0))
(defn harmonic [n] (loop [i 0 acc 0.0] (if (< i n) (recur (inc i) (+ acc (/ 1.0 (inc i)))) acc)))
(defn mixed [x] [(+ 1.5 x) (- x 0.5) (* x 2.0) (/ x 4.0) (< x 1.0) (>= 2.0 x) (> 0.25 x) (<= x 3.0)])
(defn squarings [x] (loop [k 0 z x] (if (> z 100.0) k (recur (inc k) (* z z)))))
(defn signs [x] (let [y (* x -0.0)] [y (* y -1.0) (/ 1.0 (- y 1.0)) (* y y)]))
(defn nan-order [x] (let [n (- (* x ##Inf) (* x ##Inf))] [n (< n 1.0) (> n 1.0) (<= n n) (>= 1.0 n)]))
(defn infinities [x] (let [big (* x 1.0E308)] [(* big 10.0) (- (* big -10.0)) (< big ##Inf)]))
(defn steps [x] [(inc (* x 1.0)) (dec (* x 1.0)) (inc (inc (+ x 0.5)))])
(defn escapes [x]
  (let [y (* x 3.0)]
    [y ((fn [] y)) (str y) {:y y} (hash y) (= y 6.0) (vector (+ y 1.0) y) (double? y)]))
(defn branchy [x n]
  (loop [i 0 acc 0.0]
    (if (< i n)
      (recur (inc i) (if (even? i) (+ acc x) (- acc (* 0.5 x))))
      [acc (+ acc i)])))
(defn add-to [x y] (+ (* x 1.0) y))
(defn compare-to [x y] (< (* x 1.0) y))
(defn caught [f] (try (f) (catch ClassCastException _ :class-cast)))

(println (poly 2.0) (poly 3) (poly 1/2) (poly -1.25))
(println (harmonic 10) (harmonic 0))
(println (mixed 3) (mixed 2.5))
(println (mixed 1/3) (mixed (bigint 7)))
(println (mixed 2M) (mixed (byte 3)))
(println (squarings 1.5) (squarings 2) (squarings 200.0))
(println (signs 2.0) (signs -3))
(println (nan-order 1.0))
(println (infinities 1.0) (infinities -1.0))
(println (steps 2) (steps -0.5))
(println (escapes 2) (escapes 0.5))
(println (branchy 1.5 7) (branchy 2 0))
(println (caught #(add-to 1.5 :k)) (caught #(add-to 1.5 "s")) (caught #(compare-to 2.0 :k)))
(println (let [a 0.1 b 0.2] (+ a b)) (* 1.1 1.1) (- 0.3 0.1) (/ 10.0 3))

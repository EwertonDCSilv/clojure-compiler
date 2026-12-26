;; Mandelbrot escape counts over a 300 × 300 grid of doubles.
(defn mandel [^double cr ^double ci]
  (loop [zr 0.0 zi 0.0 k 0]
    (if (or (>= k 200) (> (+ (* zr zr) (* zi zi)) 4.0)) k
      (recur (+ (- (* zr zr) (* zi zi)) cr) (+ (* 2.0 zr zi) ci) (inc k)))))
(println (loop [y 0 acc 0]
  (if (< y 300) (recur (inc y)
    (loop [x 0 acc acc] (if (< x 300) (recur (inc x) (+ acc (mandel (- (/ (* 3.0 x) 300.0) 2.0) (- (/ (* 2.0 y) 300.0) 1.0)))) acc)))
    acc)))

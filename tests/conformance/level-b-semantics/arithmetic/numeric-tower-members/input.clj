;; The host members clojure.math.numeric-tower 0.1.0 calls, in its shapes.
(ns app.main)

(defprotocol MathFunctions
  (floor [n])
  (ceil [n])
  (integer-length [n]))

(extend-type java.math.BigDecimal MathFunctions
  (floor [n] (bigint (.setScale n 0 BigDecimal/ROUND_FLOOR)))
  (ceil [n] (bigint (.setScale n 0 BigDecimal/ROUND_CEILING))))

(extend-type clojure.lang.Ratio MathFunctions
  (floor [n] (if (pos? n) (quot (. n numerator) (. n denominator))
                 (dec (quot (. n numerator) (. n denominator)))))
  (ceil [n] (if (pos? n) (inc (quot (.numerator n) (.denominator n)))
                (quot (.numerator n) (.denominator n)))))

(extend-type Double MathFunctions
  (floor [n] (Math/floor n))
  (ceil [n] (Math/ceil n)))

(extend-type clojure.lang.BigInt MathFunctions
  (integer-length [n] (.bitLength n)))

(println (floor 2.5M) (ceil 2.5M) (floor -2.5M) (ceil -2.5M) (floor 3M) (ceil 3.0M))
(println (floor 7/2) (ceil 7/2) (floor -7/2) (ceil -7/2))
(println (floor 2.7) (ceil 2.2) (floor -0.5))
(println (integer-length 1024N) (integer-length 12345678901234567890N) (integer-length -1N))
(println (.setScale 2.5M 0 BigDecimal/ROUND_UP) (.setScale -2.5M 0 BigDecimal/ROUND_DOWN))
(println (rationalize 2.0) (rationalize 1.5) (rationalize 2.50M) (rationalize 1E+3M)
         (rationalize -0.125) (rationalize 3) (rationalize 1/3))

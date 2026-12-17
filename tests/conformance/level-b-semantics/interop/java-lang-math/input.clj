(ns interop.java-lang-math)

;; java.lang.Math statics with the JVM's long and double overloads, as
;; test.check's generators use them (ADR-0028 G16, #996). Doubles with more
;; than six significant digits are compared exactly instead of printed (#619).

(prn (= Math/PI 3.141592653589793) (= Math/E 2.718281828459045) (Math/pow 2 10)
     (= (Math/pow 2.0 0.5) 1.4142135623730951) (Math/pow 0.0 -1) (Math/pow -8 (/ 1.0 3)))
(prn (Math/abs -3) (Math/abs -3.5) (Math/abs -0.0) (Math/abs Long/MIN_VALUE) (Math/abs ##-Inf))
(prn (Math/floor 1.5) (Math/floor -0.5) (Math/floor 3) (Math/ceil 1.2) (Math/ceil -0.5) (Math/ceil ##NaN))
(prn (Math/rint 2.5) (Math/rint 3.5) (Math/rint -2.5) (Math/round 2.5) (Math/round -2.5) (Math/round -0.5))
(prn (Math/round ##NaN) (Math/round 1e20) (Math/round -1e20) (Math/round 0.49999999999999994))
(prn (Math/sqrt 4.0) (= (Math/sqrt 2) 1.4142135623730951) (Math/sqrt -1) (Math/sqrt -0.0) (Math/sqrt ##Inf))
(prn (Math/max 1 2) (Math/max -3.5 2.5) (Math/max -0.0 0.0) (Math/min -0.0 0.0) (Math/max 1.0 ##NaN) (Math/min 7 -7))
(prn (Math/log Math/E) (Math/log 0) (Math/log -1) (Math/log 1) (Math/log10 1000) (Math/exp 0) (= (Math/exp 1) Math/E))
(defn scalb [^double x ^long e] (Math/scalb x (int e)))
(defn exponent [^double x] (Math/getExponent x))
(prn (scalb 1.5 4) (= (scalb 1.0 -1074) 4.9E-324) (scalb 1.0 1024) (exponent 1024.0)
     (exponent 1.0) (exponent 0.0) (exponent ##NaN) (exponent 3.0E-320))
(prn (let [r (Math/random)] (and (<= 0.0 r) (< r 1.0))) (Math/signum -2.5) (Math/signum -0.0))
(prn (try (Math/abs "x") (catch Exception _ :no-match)))

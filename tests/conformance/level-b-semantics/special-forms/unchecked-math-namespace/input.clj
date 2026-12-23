;; A truthy top-level *unchecked-math* makes the arithmetic of the following
;; forms wrap around 64 bits, until it is turned off (#1095).
(defn checked-mix [x] (try (* x Long/MAX_VALUE) (catch ArithmeticException e (.getMessage e))))

(set! *unchecked-math* :warn-on-boxed)

(defn mix [^long x] (* x (long -4658895280553007687)))
(defn add [^long x] (+ x Long/MAX_VALUE))
(defn step [^long x] (-> x (* 31) (+ 7) inc dec (- 3)))
(defn negated [^long x] (- x))
(prn (mix 3) (add 1) (inc Long/MAX_VALUE) (dec Long/MIN_VALUE))
(prn (step Long/MAX_VALUE) (negated Long/MIN_VALUE) (+ 1 2 3) (* 2 3 4))
(prn (+ 1.5 2) (* 2 2.5) '(+ 1 2))
(prn (checked-mix 3))
(prn (try (reduce + [Long/MAX_VALUE 1]) (catch ArithmeticException e (.getMessage e))))

(set! *unchecked-math* false)

(prn (try (* Long/MAX_VALUE 2) (catch ArithmeticException e (.getMessage e))))
(prn (try (inc Long/MAX_VALUE) (catch ArithmeticException e (.getMessage e))))

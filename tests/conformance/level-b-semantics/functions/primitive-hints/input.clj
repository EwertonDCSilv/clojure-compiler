(ns b.functions.primitive-hints)

(defn as-double "Returns its ^double argument." [^double x] x)
(defn as-long "Returns its ^long argument." [^long x] x)
(defn- private-long "Returns its ^long argument." [^long x] x)
(defn ^double named-double "Returns x under a ^double name tag." [x] x)
(defn vector-long "Returns x under a ^long vector tag." ^long [x] x)
(defn attr-double "Returns x under a ^double attribute map tag." {:tag double} [x] x)
(defn mixed "Coerces only its hinted parameters." [^long a b ^double c] [a b c])
(defn four "Sums four ^long parameters." [^long a ^long b ^long c ^long d] (+ a b c d))
(defn ^double five "A name tag does not limit the parameters." [a b c d e] (+ a b c d e))
(defn ^long variadic "A name tag allows a rest parameter." [& xs] (apply + xs))
(defn ^double arities "The vector tag wins over the name tag." ([x] x) (^long [x y] (+ x y)))
(defn count-down "Recurs on a ^long parameter." [^long n acc]
  (if (pos? n) (recur (dec n) (conj acc n)) acc))
(defn ^long steps "Recurs under a ^long result." [n k]
  (if (< n 10) (recur (* n 2) (inc k)) (+ k (identity 0.5))))
(defn checked "Checks a coerced ^long parameter." [^long x] {:pre [(= x 1)]} x)
(defn destructured "Coerces a ^long next to a pattern." [[a b] ^long n] [a b n])

(defn thrown
  "Applies f to args, giving the result or the kind of exception thrown."
  [f & args]
  (try (apply f args)
       (catch NullPointerException _ :npe)
       (catch ClassCastException _ :cce)
       (catch IllegalArgumentException _ :iae)))

(defn -main []
  (prn (as-double 1) (as-double 3N) (as-double 2.5) (as-double ##NaN) (as-double -0.0)
       (as-double ##Inf) (as-double ##-Inf))
  (prn (as-long 1.9) (as-long -1.9) (as-long 7N) (as-long ##NaN) (as-long -0.0)
       (as-long 9223372036854775807.0) (private-long 2.5))
  (prn (thrown as-double nil) (thrown as-double "a") (thrown as-double \a))
  (prn (thrown as-long nil) (thrown as-long \a) (thrown as-long "a") (thrown as-long 1e30)
       (thrown as-long ##Inf) (thrown as-long 100000000000000000000N))
  (prn (named-double 1) (vector-long 2.5) (attr-double 1) (thrown named-double nil)
       (thrown vector-long \a) (thrown vector-long nil))
  (prn (vector-long 1e30) (vector-long ##-Inf) (vector-long ##NaN)
       (vector-long 100000000000000000000N))
  (prn (mixed 1.5 1.5 1) (four 1.5 2.5 3.5 4.5) (five 1 2 3 4 5) (variadic 1.5 2))
  (prn (arities 1) (arities 1 2.5) (count-down 3.7 []) (steps 1 0) (checked 1.5)
       (destructured [1 2] 3.5))
  (prn (map as-long [1.5 2.5 -3.5]) ((fn [^double x] x) 2)
       (letfn [(twice [^long x] (* 2 x))] (twice 2.9)) (apply as-double [4])))
(-main)

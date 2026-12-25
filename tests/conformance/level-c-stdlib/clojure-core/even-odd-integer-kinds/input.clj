;; even? and odd? over every integer kind: the inline Long/Byte path (#1370)
;; and the BigInt path must agree with the JVM, for both signs and the limits.
(defn parities [xs] (mapv (juxt even? odd?) xs))
(prn (parities [0 1 -1 2 -2 7 -8 1048576 1048575]))
(prn (parities [Long/MAX_VALUE Long/MIN_VALUE (dec Long/MAX_VALUE) (inc Long/MIN_VALUE)]))
(prn (parities [(byte 0) (byte 3) (byte -3) (byte 127) (byte -128)]))
(prn (parities [0N 3N -3N 12345678901234567890N -12345678901234567891N]))
(prn (parities [(biginteger 6) (biginteger -7)]))
(prn (loop [n 0 evens 0 odds 0]
       (if (= n 1000)
         [evens odds]
         (recur (inc n)
                (if (even? (- n 500)) (inc evens) evens)
                (if (odd? (- n 500)) (inc odds) odds)))))
(prn (map (fn [x] (try (odd? x) (catch IllegalArgumentException e (.getMessage e)))) [2.0 "s" :k]))

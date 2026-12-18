(ns fast-path.power-two-division)

(defn divide [x]
  [(quot x 1) (mod x 1)
   (quot x 2) (mod x 2)
   (quot x 8) (mod x 8)
   (quot x 2305843009213693952) (mod x 2305843009213693952)])

(doseq [x [0 1 -1 7 -7 8 -8 9 -9
           -4611686018427387904 4611686018427387903
           Long/MIN_VALUE Long/MAX_VALUE (byte -7) 9N -9N]]
  (prn (divide x)))

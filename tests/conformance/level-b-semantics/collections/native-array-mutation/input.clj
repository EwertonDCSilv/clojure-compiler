;; aset, aclone, amap and areduce change native arrays in place, and byte
;; arrays hold signed bytes, in both engines (#1312).
(let [a (object-array [1 2])]
  (aset a 0 :x)
  (prn (vec a) (alength a) (aget a 0)))
(let [a (long-array 3)
      b (aclone a)]
  (aset a 1 7)
  (prn (vec a) (vec b) (identical? a a)))
(let [a (long-array [1 2 3])]
  (prn (areduce a i acc 0 (+ acc (aget a i)))
       (vec (amap a i r (* 2 (aget a i))))))
(let [bs (byte-array [1 2 3])]
  (aset bs 0 (byte 9))
  (prn (bytes? bs) (vec bs) (alength bs) (bytes? [1])))
(let [b (byte-array [200 -1 5])
      c (aclone b)]
  (aset c 2 (byte -7))
  (prn (vec b) (aget b 0) (vec c) (count c) (seq (byte-array 0))))

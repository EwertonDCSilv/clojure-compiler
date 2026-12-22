(ns long-array)

;; (long-array size), (long-array coll) and (long-array size init).
(prn (vec (long-array 3)) (vec (long-array [1 2.9 -3])) (vec (long-array [])))
(prn (vec (long-array 3 7)) (vec (long-array 4 [1 2])) (vec (long-array 1 [5 6 7])))
(prn (alength (long-array 5)) (= (class (long-array 1)) (class (long-array 2))))

;; aget and aset read and write in place; a ^longs hint changes nothing.
(def counts (long-array 4))
(defn first-long [^longs a] (aget a 0))
(prn (aset counts 1 5) (aset counts 3 -9223372036854775808))
(prn (aget counts 1) (vec counts) (seq counts) (count counts))
(prn (reduce + (long-array [1 2 3])) (map inc (long-array [1 2])) (first-long counts))

;; aclone, areduce and amap.
(def copy (aclone counts))
(aset copy 0 1)
(prn (vec counts) (vec copy) (= (class copy) (class counts)))
(prn (areduce counts i total 0 (+ total (aget counts i))))
(prn (vec (amap (long-array [1 2 3]) i out (* 2 (aget out i)))))

;; The JVM's errors.
(prn (try (aget counts 4) (catch ArrayIndexOutOfBoundsException e (ex-message e))))
(prn (try (aset counts -1 0) (catch ArrayIndexOutOfBoundsException e (ex-message e))))
(prn (try (aset counts 0 1.5) (catch IllegalArgumentException e (ex-message e))))
(prn (aset counts 0 (byte 3)) (aget counts 0))

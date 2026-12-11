(ns conformance.byte-array-indexed-access)

;; nth, get and contains? read a byte array by index, as clojure.lang.RT does for
;; any Java array: items are signed bytes, an index out of range is not found.
(let [b (byte-array [1 -2 127 -128])
      e (byte-array 0)]
  (println (nth b 0) (nth b 1) (nth b 3) (nth b 4 :none) (nth b -1 :none) (nth e 0 :none))
  (println (get b 2) (get b 4) (get b 4 :none) (get b :k) (get e 0 :none))
  (println (contains? b 0) (contains? b 3) (contains? b 4) (contains? b -1) (contains? e 0))
  (println (map #(nth b %) (range (count b))) (class (nth b 0))))

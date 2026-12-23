(ns interop.integer-text-and-system)

;; Integer/toHexString, toBinaryString and toOctalString, System/identityHashCode
;; and System/arraycopy over native arrays (#1078).

(println (Integer/toHexString 255) (Integer/toHexString 0) (Integer/toHexString -1)
         (Integer/toHexString Integer/MIN_VALUE) (Integer/toBinaryString 10) (Integer/toBinaryString -2)
         (Integer/toOctalString 8) (Integer/toOctalString -8))
(def k :a)
(println (int? (System/identityHashCode k)) (= (System/identityHashCode k) (System/identityHashCode k))
         (System/identityHashCode nil))
(let [a (object-array 2)] (System/arraycopy (object-array [1 2]) 0 a 0 2) (println (vec a)))
(let [a (object-array [1 2 3 4 5])] (System/arraycopy a 0 a 1 3) (println (vec a)))
(let [a (object-array [1 2 3 4 5])] (System/arraycopy a 2 a 0 3) (println (vec a)))
(let [a (long-array [1 2 3]) b (long-array 4)] (System/arraycopy a 1 b 2 2) (println (vec b)))
(let [a (object-array [1 2])] (System/arraycopy a 0 a 0 0) (System/arraycopy a 2 a 0 0) (println (vec a)))
(defn attempt [f] (try (f) :ok (catch Exception e [(.getName (class e)) (ex-message e)])))
(let [src (object-array 2) dst (object-array 2)]
  (println (attempt #(System/arraycopy src 0 dst 1 2)))
  (println (attempt #(System/arraycopy src 1 dst 0 2)))
  (println (attempt #(System/arraycopy src -1 dst 0 1)))
  (println (attempt #(System/arraycopy src 0 dst -1 1)))
  (println (attempt #(System/arraycopy src 0 dst 0 -1)))
  (println (attempt #(System/arraycopy src 0 (long-array 2) 0 1)))
  (println (attempt #(System/arraycopy [1 2] 0 dst 0 1))))

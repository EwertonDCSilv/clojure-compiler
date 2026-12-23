;; any?, seqable?, indexed?, associative?, double? and not-any? over the
;; native value kinds, called directly and as values (#1075).

(defrecord Point [x y])

(def samples
  [nil [] '() (list 1) {} #{} "s" (->Point 1 2) (lazy-seq [1]) (range 3) (map inc [1])
   (sorted-map) (sorted-set) (object-array 1) (seq [1 2]) (cons 1 nil) (StringBuilder. "a")
   1 :k 's \c 1.5 inc (atom 1) (first {:a 1}) (subvec [1 2] 1) 2N 1/2 1.5M])

(println (mapv any? samples))
(println (mapv seqable? samples))
(println (mapv indexed? samples))
(println (mapv associative? samples))
(println (mapv double? samples))
(println (filter double? [1 1.0 2.5 3N]) (remove seqable? [1 nil [2] :k]))
(println (not-any? odd? [2 4]) (not-any? odd? [2 3]) (not-any? odd? []) (not-any? nil? [1]))
(println (map not-any? [even? odd?] [[1 3] [1 3]]) (every? any? [nil false]))

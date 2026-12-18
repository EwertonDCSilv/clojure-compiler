;; map and filter with no collection return transducers.
(prn (transduce (map inc) conj [1 2 3]) (transduce (map inc) + 0 []))
(prn (transduce (filter odd?) conj [1 2 3 4 5]) (transduce (filter odd?) + 0 []))
(prn (transduce (comp (filter odd?) (map #(* % %))) + 0 (range 10))
     (transduce (comp (map inc) (filter even?)) conj '(1 2 3 4)))
;; The step arity of map accepts several inputs.
(let [rf ((map +) conj)]
  (prn (rf [] 1) (rf [] 1 2) (rf [] 1 2 3) (rf) (rf [9])))
;; Init and completion pass through to the wrapped reducing function.
(prn (transduce (map inc) (completing conj count) [] [1 2 3])
     (((filter odd?) (completing conj count))))
;; reduced from downstream propagates through map and filter.
(defn stop-at [n]
  (fn [rf] (fn ([] (rf)) ([acc] (rf acc))
             ([acc x] (if (>= x n) (reduced acc) (rf acc x))))))
(prn (transduce (comp (map inc) (stop-at 4)) conj (range))
     (transduce (comp (filter even?) (stop-at 6)) conj (range)))
;; The collection arities are unchanged.
(prn (map inc [1 2]) (filter odd? [1 2 3]) (map + [1 2] [10 20]))

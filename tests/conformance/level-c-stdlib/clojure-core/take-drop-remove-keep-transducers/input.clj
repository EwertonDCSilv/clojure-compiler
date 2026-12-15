;; take, drop, remove and keep with no collection return transducers.
(prn (transduce (take 2) conj (range)) (transduce (take 0) conj [1 2])
     (transduce (take 5) conj [1 2]))
(prn (transduce (drop 2) conj [1 2 3 4]) (transduce (drop 0) conj [1 2])
     (transduce (drop 9) conj [1 2]))
(prn (transduce (remove odd?) conj (range 6)) (transduce (remove odd?) conj []))
(prn (transduce (keep #(when (odd? %) (* 10 %))) conj (range 6))
     (transduce (keep identity) conj [1 nil false 2]))
;; Each application of the same transducer starts with fresh state.
(def xf (comp (drop 1) (take 2)))
(prn (transduce xf conj [1 2 3 4]) (transduce xf conj [5 6 7 8]))
;; take stops an infinite input; the completion still runs once.
(def calls (atom 0))
(prn (transduce (comp (drop 1) (take 2) (map inc)) (completing conj (fn [r] (swap! calls inc) r)) [] (range))
     @calls)
;; The collection arities are unchanged.
(prn (take 2 [1 2 3]) (drop 2 [1 2 3]) (remove odd? [1 2 3]) (keep identity [1 nil false 2]))

;; completing adds a completion arity to a two-argument reducing function.
(def rf (completing +))
(prn (rf) (rf 5) (rf 1 2))
(def rf2 (completing conj (fn [acc] (into [] (reverse acc)))))
(prn (rf2) (rf2 [1 2 3]) (rf2 [1] 2))
;; The completion function sees the final accumulator once per call.
(def seen (atom []))
(def rf3 (completing max (fn [r] (swap! seen conj r) (* 10 r))))
(prn (rf3 (reduce rf3 0 [3 9 4])) @seen)
;; The init arity calls f with no arguments.
(prn ((completing (fn ([] :init) ([a b] [a b])))))

;; Hand-written transducers: the core map/filter arities arrive with #880.
(defn inc-xf [rf]
  (fn ([] (rf)) ([acc] (rf acc)) ([acc x] (rf acc (inc x)))))
(defn stop-after [n]
  (fn [rf]
    (let [seen (atom 0)]
      (fn ([] (rf))
          ([acc] (rf acc))
          ([acc x] (swap! seen inc)
                   (let [r (rf acc x)] (if (>= @seen n) (reduced r) r)))))))

;; Without init, transduce starts from (f).
(prn (transduce inc-xf + [1 2 3]) (transduce inc-xf + []) (transduce inc-xf conj '(1 2)))
(prn (transduce inc-xf + 10 [1 2 3]) (transduce inc-xf conj [] (range 4)))
;; Every reducible input shape.
(prn (transduce identity conj [] (sorted-set 3 1 2))
     (transduce identity conj [] (sorted-map :a 1 :b 2))
     (transduce identity + 0 (take 5 (range))))
;; The completion arity runs exactly once, also after an early stop.
(def calls (atom 0))
(def counting (completing conj (fn [r] (swap! calls inc) r)))
(prn (transduce (stop-after 2) counting [] [1 2 3 4 5]) @calls)
(prn (transduce (stop-after 10) counting [] [1 2]) @calls)
;; A fresh transducer state per transduce call.
(def xf (stop-after 1))
(prn (transduce xf conj [] [7 8]) (transduce xf conj [] [9 10]))
;; The completion result is returned.
(prn (transduce identity (completing + str) 0 [1 2 3]))

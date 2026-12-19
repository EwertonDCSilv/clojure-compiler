(ns c.ensure-reduced)

(let [boxed (ensure-reduced nil)
      calls (atom [])]
  (prn (reduced? boxed) (unreduced boxed) (identical? boxed (ensure-reduced boxed)))
  (prn (unreduced (clojure.core/ensure-reduced false)))
  (prn (reduce (fn [acc x]
                 (swap! calls conj x)
                 (if (= x 3)
                   (ensure-reduced (reduced acc))
                   (+ acc x)))
               0 [1 2 3 4])
       @calls))

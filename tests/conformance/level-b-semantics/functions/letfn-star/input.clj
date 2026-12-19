(ns functions.letfn-star)

;; The JVM `letfn` macro emits this shape: name/(fn name ...) pairs.
(prn (letfn* [ev? (fn ev? [n] (if (zero? n) true (od? (dec n))))
              od? (fn od? [n] (if (zero? n) false (ev? (dec n))))]
       [(ev? 10) (od? 7) (ev? 3)]))

(defn counter [start]
  (letfn* [step (fn step
                  ([] (step 1))
                  ([k] (+ start k)))]
    [(step) (step 5)]))
(prn (counter 10))

(prn (letfn* [fact (fn fact [n acc] (if (zero? n) acc (recur (dec n) (* n acc))))]
       (fact 10 1)))

(ns c.max-min-jvm-semantics)

(defn extremes [a b] [(max a b) (min a b)])
(def nan (let [inf (* 1e308 10.0)] (- inf inf)))

;; The chosen operand keeps its type: integer or double.
(println (extremes 3 2.5) (extremes 1 2.5) (extremes 2.0 2) (extremes 2 2.0))
;; A NaN operand wins in either position, in calls and through values.
(println (max nan 1) (max 1 nan) (min nan 1) (min 1 nan))
(println (extremes nan 0.5) (reduce max [1 nan 3]) (apply min [2 nan]))
;; Fixnum fast path at the boundaries and with negative values.
(println (max -9 -10) (min -9 -10) (max 0 -0))
(println (extremes 4611686018427387903 -4611686018427387904))
;; Operands are evaluated once, left to right.
(let [log (atom [])
      tap (fn [x] (swap! log conj x) x)]
  (println (max (tap 1) (tap 2)) (min (tap 3) (tap 0)) @log))
;; NaN and the infinities print as on the JVM.
(let [inf (* 1e308 10.0)] (println inf (- inf) [inf (- inf)] (pr-str nan)))

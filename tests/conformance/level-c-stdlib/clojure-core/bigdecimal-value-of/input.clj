(ns conformance.bigdecimal-value-of)

;; BigDecimal/valueOf, as clojure.spec.gen.alpha's decimal? generator calls
;; it: a long at scale 0, a double from its Double.toString text.
(println (BigDecimal/valueOf 12) (BigDecimal/valueOf 2.5) (BigDecimal/valueOf 0.1)
         (BigDecimal/valueOf -7) (class (BigDecimal/valueOf 3))
         (= 2.5M (BigDecimal/valueOf 2.5)) (BigDecimal/valueOf 1.0E10))

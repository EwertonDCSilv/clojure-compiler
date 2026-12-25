;; The numeric tower matrix with Ratio and BigDecimal operands (#1200): the
;; result and its class for + - * / of each pair of Long, Double, Ratio,
;; BigInt and BigDecimal. The samples keep every Double result exact in a
;; few digits. specs/NUMERIC_CONTRACT.md lists the rows.
(defn kind [x]
  (cond (instance? Long x) "long"
        (instance? Double x) "double"
        (ratio? x) "ratio"
        (instance? clojure.lang.BigInt x) "bigint"
        (decimal? x) "bigdec"
        :else "other"))

(defn cell [x] (str (pr-str x) ":" (kind x)))

(def samples [["long" 4] ["double" 2.0] ["ratio" 1/2] ["bigint" 4N] ["bigdec" 2.5M]])

(doseq [[op f] [["+" +] ["-" -] ["*" *] ["/" /]] [ka a] samples [kb b] samples]
  (println op ka kb (cell (f a b))))

(println "/ long" (cell (/ 6 4)) (cell (/ 6 3)) (cell (/ -6 4)))
(println "=" (= 1/2 0.5) (== 1/2 0.5) (= 2 2N) (= 2.5M 2.50M) (== 2.5M 2.50M) (compare 1/2 0.5))

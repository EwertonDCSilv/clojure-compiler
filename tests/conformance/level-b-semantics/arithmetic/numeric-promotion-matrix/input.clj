;; The numeric promotion matrix over Long, Double and BigInt (#1200): the
;; result and its class for + - * of each pair, the promoting and wrapping
;; operators at Long/MAX_VALUE and Long/MIN_VALUE, quot/rem/mod signs and
;; mixed equality. specs/NUMERIC_CONTRACT.md lists the rows.
(defn kind [x]
  (cond (instance? Long x) "long"
        (instance? Double x) "double"
        (instance? clojure.lang.BigInt x) "bigint"
        :else "other"))

(defn cell [x] (str (pr-str x) ":" (kind x)))

(def samples [["long" 6] ["double" 1.5] ["bigint" 6N]])

(doseq [[op f] [["+" +] ["-" -] ["*" *]] [ka a] samples [kb b] samples]
  (println op ka kb (cell (f a b))))

(doseq [[op f] [["-" -] ["+'" +'] ["*'" *'] ["unchecked-add" unchecked-add]
                ["unchecked-subtract" unchecked-subtract]
                ["unchecked-multiply" unchecked-multiply]]]
  (println op "max 2" (cell (f Long/MAX_VALUE 2))))

(doseq [[op f a] [["inc'" inc' Long/MAX_VALUE] ["unchecked-inc" unchecked-inc Long/MAX_VALUE]
                  ["dec'" dec' Long/MIN_VALUE] ["unchecked-dec" unchecked-dec Long/MIN_VALUE]
                  ["unchecked-negate" unchecked-negate Long/MIN_VALUE]]]
  (println op (cell (f a))))

(doseq [[op f] [["quot" quot] ["rem" rem] ["mod" mod]] [a b] [[7 2] [-7 2] [7 -2] [7N 2]]]
  (println op a b (cell (f a b))))

(println "/" (cell (/ 6 3)) (cell (/ 6 1.5)) (cell (/ 6N 3)))

(doseq [[a b] [[1 1.0] [1 1N] [1.0 1N] [2 2]]]
  (println "=" a b (= a b) (== a b) (compare a b)))

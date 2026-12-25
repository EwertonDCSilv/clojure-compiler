;; extend-protocol and extend over JDK classes, as clojure.data.json extends
;; its JSONWriter (#1260).
(defprotocol Describe (describe [x]))

(extend-protocol Describe
  nil (describe [_] :nil)
  Long (describe [x] [:long x])
  Double (describe [x] [:double x])
  clojure.lang.Ratio (describe [x] [:ratio (numerator x) (denominator x)])
  clojure.lang.BigInt (describe [x] [:bigint x])
  java.math.BigInteger (describe [x] [:biginteger (str x)])
  java.math.BigDecimal (describe [x] [:bigdec x])
  clojure.lang.Named (describe [x] [:named (name x)])
  java.lang.CharSequence (describe [x] [:chars (count (str x))])
  java.util.Map (describe [x] [:map (count x)])
  java.util.Collection (describe [x] [:coll (count x)])
  java.util.UUID (describe [x] :uuid)
  java.lang.Object (describe [x] :object))

;; Classes no native value belongs to compile; their bodies are never called.
(extend java.lang.Short Describe {:describe (fn [x] [:short x])})
(extend java.lang.Float Describe {:describe (fn [x] [:float x])})
(extend java.util.concurrent.atomic.AtomicInteger Describe {:describe (fn [x] :atomic)})
(extend java.time.Instant Describe {:describe (fn [x] :instant)})
(extend java.sql.Date Describe {:describe (fn [x] :sql-date)})

(prn (describe 1.5) (describe -0.25) (describe 3) (describe nil))
(prn (describe 3/4) (describe 7N) (describe (biginteger 8)) (describe 2.50M))
(prn (describe :k) (describe 'a/s) (describe "text") (describe (StringBuilder. "ab")))
(prn (describe {:a 1}) (describe [1 2]) (describe '(1)) (describe #{1 2 3}) (describe (map inc [1])))
(prn (describe (first {:a 1})) (describe (java.util.UUID/fromString "00000000-0000-0000-0000-000000000001")) (describe \c) (describe true))

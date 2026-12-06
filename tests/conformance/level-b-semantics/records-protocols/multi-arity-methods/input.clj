(ns b.records-protocols.multi-arity-methods)

;; Shape of io.pedestal.log: protocol methods with several arities, implemented
;; per arity by extend-protocol (including nil), extend-type and inline record
;; methods.

(defprotocol LoggerSource
  (-level-enabled? [t level-key] "Whether the level is on.")
  (-info [t body] [t body throwable]))

(defrecord Collector [lines])

(extend-protocol LoggerSource
  nil
  (-level-enabled? [_ _level-key] false)
  (-info
    ([_ _body] nil)
    ([_ _body _throwable] nil))

  clojure.lang.IPersistentVector
  (-level-enabled? [_ level-key] (= level-key :info))
  (-info
    ([v body] (conj v body))
    ([v body throwable] (conj (conj v body) (.getMessage throwable)))))

(extend-type Collector
  LoggerSource
  (-level-enabled? [_ _] true)
  (-info
    ([c body] (update c :lines conj body))
    ([c body throwable] (update c :lines conj [body (.getMessage throwable)]))))

(defprotocol Weighed
  (weight [x] [x unit]))

(defrecord Box [n]
  Weighed
  (weight [_] n)
  (weight [_ unit] (str n unit)))

(println (-level-enabled? nil :info) (-info nil "a") (-info nil "a" (RuntimeException. "e")))
(println (-level-enabled? [] :info) (-info [] "a") (-info [:x] "b" (RuntimeException. "boom")))
(println (:lines (-info (-info (->Collector []) "one") "two" (IllegalStateException. "bad"))))
(println (weight (->Box 3)) (weight (->Box 3) "kg"))
(println (map (fn [f] (f [] "z")) [-info]))

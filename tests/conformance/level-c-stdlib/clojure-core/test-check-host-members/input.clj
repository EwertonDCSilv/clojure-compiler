(ns test-check-host-members)

;; java.lang.Error and java.lang.ThreadDeath are Throwables a catch can name.
(prn (try (throw (Error. "boom")) (catch ThreadDeath _ :death) (catch Error e (ex-message e))))
(prn (try (throw (ThreadDeath.)) (catch java.lang.ThreadDeath t (class t))))
(prn (instance? Throwable (ThreadDeath.)) (instance? Exception (Error.)))

;; BigInteger.shiftLeft: a negative distance shifts right.
(prn (.shiftLeft (biginteger 1) 2) (.shiftLeft (biginteger 1) 70))
(prn (.shiftLeft (biginteger -3) 65) (.shiftLeft (biginteger 1024) -3))
(prn (bigint (.shiftLeft (biginteger 1) 64)))

;; (UUID. msb lsb) from the two 64-bit halves.
(prn (java.util.UUID. 1 2))
(prn (java.util.UUID. -1 -1) (java.util.UUID. 0 0))
(prn (java.util.UUID. 0x123456789abcdef0 -0x123456789abcdef1))
(prn (= (java.util.UUID. 1 2) #uuid "00000000-0000-0001-0000-000000000002"))

;; clojure.lang.MultiFn and get-method.
(defmulti shape :kind)
(defmethod shape :circle [m] (str "circle " (:r m)))
(defmethod shape :default [m] (str "other " (:kind m)))
(defn plain [x] x)
(prn (instance? clojure.lang.MultiFn shape) (instance? clojure.lang.MultiFn plain))
(prn ((get-method shape :circle) {:r 2}))
(prn ((get-method shape :square) {:kind :square}))
(defmulti strict :kind)
(defmethod strict :a [_] :a)
(prn (nil? (get-method strict :b)) ((get-method strict :a) {}))

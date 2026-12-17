(ns numeric-equality-probe)

(prn (== 1 1.0) (= 1 1.0) (== (byte 1) 1 1.0) (== 1 1.0 2))
(prn (== 9007199254740993 9007199254740992)
     (== 9007199254740993 9007199254740992.0))
(prn (== :unary) (== 1 2 :ignored)
     (try (== 1 :invalid) (catch Exception _ :invalid-number)))
(prn ((identity ==) 0.0 -0.0)
     (let [== (fn [_ _] :shadowed)]
       [(== 1 1) (clojure.core/== 1 1.0)]))

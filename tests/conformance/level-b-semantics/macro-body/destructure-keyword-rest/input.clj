(defn opts [& {:keys [a b] :or {b 2}}] [a b])
(prn (opts :a 1) (opts :a 1 :b 3))

(prn (assoc {:a 1} :b 2) (dissoc {:a 1 :b 2} :a) (update {:a 1} :a inc))

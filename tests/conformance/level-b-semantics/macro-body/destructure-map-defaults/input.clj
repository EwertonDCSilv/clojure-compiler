(let [{:keys [a b] :or {b 9} :as m} {:a 1}]
  (prn a b m))

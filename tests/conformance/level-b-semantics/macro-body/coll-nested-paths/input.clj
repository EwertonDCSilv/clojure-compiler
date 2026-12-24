(prn (get-in {:a {:b 1}} [:a :b])
     (assoc-in {} [:a :b] 1)
     (update-in {:a {:b 1}} [:a :b] inc))

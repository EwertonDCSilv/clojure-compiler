(defrecord R [a b])
(let [r (with-meta (assoc (->R 1 2) :extra 3) {:tag :kept})]
  (doseq [[ks expected record-result?]
          [[[:a] {:b 2 :extra 3} false]
           [[:extra] (->R 1 2) true]
           [[:a :b] {:extra 3} false]
           [[:missing] r true]]]
    (let [result (apply dissoc r ks)]
      (println (= expected result) (= record-result? (record? result)) (meta result)))))

(let [r (reduce (fn [rec n] (assoc rec n n)) (->R 1 2) (range 12))
      extra-removed (dissoc r 7)
      field-removed (dissoc extra-removed :b)]
  (println (= 13 (count extra-removed)) (record? extra-removed)
           (= 12 (count field-removed)) (record? field-removed)
           (= 1 (:a field-removed)) (contains? field-removed 7)))

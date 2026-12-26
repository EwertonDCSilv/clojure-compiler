(defmacro probe []
  (list 'quote
        [(mapcat vector [1 2] [:a :b])
         (clojure.core/mapcat vector [1 2] [:a])
         (meta (vary-meta 'x assoc :a 1 :b 2))
         (meta (clojure.core/vary-meta 'x assoc :a 1 :b 2))]))
(prn (probe))

;; into with and without a transducer (#882): every target shape, metadata kept.
(prn (into) (into [1]) (into [1] [2 3]) (into '(1) [2 3]) (into {} [[:a 1] [:b 2]]) (into #{} [1 1 2]))
(prn (into [] (map inc) [1 2 3]) (into '() (map inc) [1 2]) (into {} (map (fn [k] [k (name k)])) [:a :b])
     (into (sorted-set) (filter odd?) (range 8)))
(prn (meta (into (with-meta [1] {:k 1}) [2])) (meta (into (with-meta {} {:m 2}) (map identity) [[:a 1]]))
     (meta (into (with-meta #{} {:s 3}) (take 1) [1 2])))
(prn (into [] (comp (map inc) (take 2)) (range)) (into [:x] (dedupe) [1 1 2 2 1]))

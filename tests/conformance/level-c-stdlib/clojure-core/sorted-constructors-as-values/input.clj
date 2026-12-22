(ns c.sorted-constructors-as-values)

(defn attempt
  "Calls `f`, returning its result or the class and message of what it throws."
  [f]
  (try (f) (catch Exception e [(.getName (class e)) (ex-message e)])))

(defn -main []
  (prn (apply sorted-map [:b 2 :a 1]) (map sorted-set [[3 1] [2]]) (apply sorted-set [3 1 2 1]))
  (prn (apply sorted-map-by > [1 :a 3 :c 2 :b]) (sorted-set-by > 1 3 2) (sorted-map-by compare "b" 2 "a" 1))
  (let [desc (sorted-set-by (fn [a b] (compare b a)) 5 1 4)
        by-len (sorted-map-by #(< (count %1) (count %2)) "ccc" 3 "a" 1 "bb" 2)]
    (prn desc (conj desc 3) (contains? desc 4) (get desc 9) (first desc) (seq desc))
    (prn by-len (assoc by-len "dd" 22) (get by-len "zz") (keys by-len) (dissoc by-len "a"))
    (prn (= desc #{1 4 5}) (= (sorted-set 1 4 5) desc) (count desc) (sorted? desc) (meta (with-meta desc {:m 1}))))
  (prn (sorted-set-by >) (sorted-map-by >) (into (sorted-set-by >) (range 5)))
  (prn (attempt #(sorted-map :a)) (attempt #(apply sorted-map [:a 1 :b]))))
(-main)

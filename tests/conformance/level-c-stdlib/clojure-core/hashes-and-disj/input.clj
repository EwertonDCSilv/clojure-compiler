;; disj, hash with the JVM's values, hash-ordered-coll, hash-unordered-coll,
;; mix-collection-hash and ifn?, called directly and as values (#1074).

(println (disj #{1 2} 1) (disj #{1 2} 3) (disj #{1 2 3} 1 3) (disj #{1}) (disj nil 1)
         (disj (sorted-set 3 1 2) 2) (meta (disj (with-meta #{1 2} {:m 1}) 1)))
(println (map disj [#{:a :b} #{:c}] [:a :c]) (reduce disj #{1 2 3 4} [2 4]))
(println (= (hash [1 2]) (hash-ordered-coll [1 2])) (= (hash #{1}) (hash-unordered-coll #{1}))
         (= (hash {:a 1}) (hash-unordered-coll {:a 1})) (= (hash '(1 2)) (hash [1 2]) (hash (seq [1 2])))
         (= (hash (range 3)) (hash [0 1 2])))
(println (map hash [nil true false 0 1 -1 42 Long/MAX_VALUE Long/MIN_VALUE 4294967296]))
(println (map hash [1.5 -0.0 0.0 2.0 \a \é "" "a" "ab" "héllo" "日本" :a :b/c :clojure.core/x 'a 'b/c]))
(println (map hash [18446744073709551616N -18446744073709551616N 1/2 -3/4 (/ 18446744073709551616N 3)
                    2N (biginteger 5) 9223372036854775808N])
         (hash (sorted-set 1 2)) (hash (sorted-map :a 1))
         (hash (conj clojure.lang.PersistentQueue/EMPTY 1 2)) (hash (lazy-seq [1 2])))
(println (map hash [[] '() {} #{} [1] [1 2] [nil] {:a 1} #{1 2} [[1] #{:x}] {:k [1 "s"]}]))
(println (hash-ordered-coll []) (hash-ordered-coll [1 2 3]) (hash-unordered-coll #{}) (hash-unordered-coll [3 2 1])
         (mix-collection-hash 1 2) (mix-collection-hash 0 0) (mix-collection-hash -12345 7))
(println (map ifn? [inc :k 'a {} #{} [] "s" 1 nil (fn []) (atom 1) (sorted-map)]))

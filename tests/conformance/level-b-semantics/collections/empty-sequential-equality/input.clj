;; Empty sequential collections are equal across list, vector and seq types,
;; and equal values hash alike in maps and sets (#1058).
(prn (= () []) (= [] ()) (not= () []) (= (list) (vector)))
(prn (= () (lazy-seq nil)) (= [] (lazy-seq nil)) (= (lazy-seq nil) []))
(prn (= () (range 0)) (= [] (take 0 [1])) (= () (rest [1])))
(prn (= '(1) [1]) (= () {}) (= () #{}) (= [] nil) (= () nil))
(prn (get {() :list} []) (get {[] :vector} ()) (get {[] :vector} (lazy-seq nil)))
(prn (count (assoc {} () 1 [] 2)) (count (hash-set () [] (lazy-seq nil))))
(prn (contains? #{[]} ()) (contains? (hash-set ()) []))

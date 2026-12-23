(ns user)

;; ffirst, find, distinct?, not-empty
(prn (ffirst [[1 2] [3]]) (ffirst nil) (ffirst []))
(prn (find {:a 1 :b nil} :a) (find {:a 1 :b nil} :b) (find {:a 1} :z) (find nil :a))
(prn (find [10 20 30] 1) (find [10 20] 5))
(prn (distinct? 1) (distinct? 1 2) (distinct? 1 2 1) (distinct? :a :b :c :d))
(prn (not-empty []) (not-empty nil) (not-empty [1]) (not-empty {:a 1}) (not-empty ""))

;; cycle, reductions: lazy, so infinite sources work
(prn (take 7 (cycle [1 2 3])) (cycle []) (cycle nil))
(prn (take 4 (cycle (range))))
(prn (reductions + [1 2 3 4]) (reductions + []) (reductions + 10 [1 2]) (reductions conj [] [1 2]))
(prn (take 5 (reductions + (range))))
(prn (reductions (fn [a x] (if (> a 5) (reduced a) (+ a x))) [1 2 3 4 5]))

;; keep-indexed, partition-all
(prn (keep-indexed (fn [i x] (when (odd? i) x)) [:a :b :c :d :e]) (keep-indexed vector nil))
(prn (take 2 (keep-indexed (fn [i x] (when (even? i) (* x x))) (range))))
(prn (partition-all 2 [1 2 3 4 5]) (partition-all 3 2 [1 2 3 4 5 6]) (partition-all 2 nil))
(prn (take 2 (partition-all 2 (range))))

;; nthrest, nthnext, split-at
(prn (nthrest [1 2 3 4] 2) (nthrest [1 2] 5) (nthrest [1 2] 0) (nthrest nil 1))
(prn (nthnext [1 2 3 4] 2) (nthnext [1 2] 5) (nthnext [1 2] 0) (nthnext nil 1))
(prn (take 2 (nthrest (range) 3)) (take 2 (nthnext (range) 3)))
(prn (nthrest nil 0) (nthrest '(1 2) 5) (nthrest (map inc [1 2]) 1) (nthrest [1 2] -1) (nthrest "abc" 1))
(prn (nthnext [] 0) (nthnext [1 2] -1) (nthnext (map inc [1 2]) 1))
(prn (split-at 2 [1 2 3 4]) (split-at 0 [1 2]) (split-at 5 [1 2]) (split-at 1 nil))
(prn (split-at -1 [1 2]) (split-at 1 "ab") (find {nil 1} nil) (find [1] -1))

;; tree-seq, dedupe, trampoline
(prn (tree-seq sequential? seq [1 [2 [3 4]] 5]))
(prn (map :id (tree-seq :kids :kids {:id 1 :kids [{:id 2} {:id 3 :kids [{:id 4}]}]})))
(prn (take 3 (tree-seq (constantly true) (fn [n] [(inc n)]) 0)))
(prn (dedupe [1 1 2 2 2 3 1 1]) (dedupe []) (dedupe nil) (transduce (dedupe) conj [] [1 1 2 1]))
(prn (take 3 (dedupe (cycle [1 1 2]))))
(defn countdown [n] (if (pos? n) #(countdown (dec n)) :done))
(prn (trampoline countdown 100000) (trampoline (fn [] 5)) (trampoline + 1 2))

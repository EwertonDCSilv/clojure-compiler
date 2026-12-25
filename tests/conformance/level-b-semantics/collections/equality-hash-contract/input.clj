;; The equality/hash contract (#1201): values that are = hash alike, and hash
;; returns the JVM's hasheq, in compiled code and in the bootstrap engine
;; that expands macros at build time.

(def equal-pairs
  [[1 1N] [0 -0] [0.0 -0.0] [[1 2] '(1 2)] [[1 2] (range 1 3)] [[] '()]
   [{:a 1 :b 2} {:b 2 :a 1}] [#{1 2 3} #{3 2 1}] [{[1] :v} {'(1) :v}]
   [(lazy-seq (cons 1 (lazy-seq (list 2)))) [1 2]] ["ab" (str "a" "b")]
   [(keyword "a" "b") :a/b] [(symbol "x") 'x] [(with-meta [1] {:m 1}) [1]]])

(doseq [[i [a b]] (map-indexed vector equal-pairs)]
  (println i (= a b) (= (hash a) (hash b)) (hash a)))

(println (map hash [nil true false 0 1 -1 42 Long/MAX_VALUE Long/MIN_VALUE 5N]))
(println (map hash [1.5 -0.0 2.0 \a "" "a" "abc" "abcd" "héllo" "日本"]))
(println (map hash ['a 'abc 'b/c :a :b/c :clojure.core/x]))
(println (map hash [[] '() {} #{} [1 2] {:a 1} #{1 2} [[1] #{:x}] {:k [1 "s"]} (range 3)]))
(println (let [a (atom 1)] (= (hash a) (hash a))) (let [f (fn [] 1)] (= (hash f) (hash f))))

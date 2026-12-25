;; drop always returns a seq, repeat and take-nth accept a non-integer count
;; as the JVM's long coercion and drop loop do, and merge conjes nil onto a
;; seq or vector accumulator (#1060).
(prn (drop 0 "") (drop -1 nil) (drop 0 nil) (drop 0 [1 2]) (drop 1 [1 2]) (drop 5 [1 2]))
(prn (drop 0 '(1 2)) (drop 1 "ab") (drop 1.5 [1 2 3]) (seq? (drop 0 [1])))
(prn (repeat 2.5 :k) (repeat 0.5 :k) (repeat -1 :k) (repeat 3 :k) (repeat 0 :k))
(prn (vec (take-nth 1.5 [1 2 3])) (vec (take-nth 2.5 (range 10))) (vec (take-nth 1 [1 2])))
(prn (take 3 (take-nth 0 [7 8])) (take-nth 2 nil))
(prn (merge (range 3) nil) (merge [1] nil) (merge nil nil) (merge {:a 1} nil)
     (merge nil {:a 1}) (merge '(1) {:a 1}) (merge {:a 1} nil {:b 2}))
(prn (apply {} 0 {:a 1}) (apply {:a 1} [:a]))

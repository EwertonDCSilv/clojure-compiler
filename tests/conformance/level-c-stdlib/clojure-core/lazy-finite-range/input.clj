;; A finite range is a lazy seq realized in chunks (#1509), with the items,
;; order and types of the JVM's ranges.
(println (range 5) (range 0) (range -3) (range 2 7) (range 7 2) (range 10 0 -3) (range 0 10 4))
(println (range 0 1 0.25) (range 2.5) (range 1/2 3) (range 5N) (range 2 5N) (range -1 -2.5 -0.5))
(println (count (range 31)) (count (range 32)) (count (range 33)) (count (range 64)) (count (range 65)))
(println (last (range 32)) (last (range 33)) (nth (range 100) 63) (nth (range 100) 64) (nth (range 0 100 3) 20))
(println (take 4 (range 1000000000000)) (first (range 7 100000000000000)) (nth (range 1 10000000000) 40))
(println (reduce + (range 1000)) (reduce + (range 0 1000 7)) (apply + (range 100)) (vec (range 40 35 -1)))
(println (= (range 5) [0 1 2 3 4]) (= (range 0) ()) (= (range 3) '(0 1 2)) (hash (range 3)) (hash (range 40)))
(println (str (range 3)) (pr-str (range 0)) (seq (range 0)) (empty? (range 0)) (empty? (range 1)) (seq? (range 3)))
(println (map inc (range 3)) (filter odd? (range 70)) (drop 60 (range 66)) (drop 98 (range 100)))
(println (into [] (comp (map inc) (filter even?)) (range 10)) (sequence (map -) (range 4)) (vec (rseq (vec (range 5)))))
(println (let [r (range 40)] [(first r) (second r) (nth r 39) (count r)]))
;; Fixnum ranges take the runtime's native chunks (#1515); bounds past 62 bits
;; and the Long limits stay exact.
(println (range 4611686018427387900 4611686018427387906 2) (range 4611686018427387901 4611686018427387903 5)
         (range -4611686018427387902 -4611686018427387906 -1) (range (- Long/MAX_VALUE 2) Long/MAX_VALUE)
         (range (+ Long/MIN_VALUE 2) Long/MIN_VALUE -1))
(println (count (range 0 10000 3)) (nth (range 5000 0 -7) 600) (last (range 1 100000)) (count (range -50 50 33)))

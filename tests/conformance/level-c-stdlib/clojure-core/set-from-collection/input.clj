;; `set` returns a set of the items of a collection; `hash-set` keeps its
;; arguments as items. Sets with several items are sorted before printing.
(println (sort (set [3 1 2 2])) (set nil) (set []) (sort (set "aba")))
(println (sort (set '(2 1 1))) (sort (set (map inc [1 2 2]))) (sort (set (range 3))))
(println (set {:a 1}) (set (keys {:a 1})) (sort (set #{1 2})) (sort (set (sorted-set 3 1))))
(println (map set [[1 1] [2 2]]) (apply set [[5 5]]) (= #{1 2} (set [2 1 1])) (set? (set [])))
(println (hash-set [1 2 2]) (hash-set nil) (count (hash-set 1 2 2)))
(let [s (with-meta (sorted-set 3 1) {:k 1}) t (set s)]
  (println t (sorted? t) (meta t) (= s t) (identical? t (set t))))

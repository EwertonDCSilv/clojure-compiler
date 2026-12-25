;; nil sorts before every other value, as Clojure's compare does (#1059).
(prn (compare nil 1) (compare 1 nil) (compare nil nil) (compare nil "a") (compare "a" nil))
(prn (compare nil :k) (compare [1] nil) (compare nil 1.5))
(prn (sort [3 nil 1]) (sort-by identity [2 nil 1]) (sort > [3 1 2]))
(prn (sorted-set 3 nil 1) (keys (sorted-map 2 :b nil :n 1 :a)))
(prn (sort-by :k [{:k 2} {:k nil} {:k 1}]))

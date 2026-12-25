;; str of a collection or seq is its toString, the readable pr-str form of its
;; items, where print would drop the quotes of strings and the backslash of
;; chars (#1291).

(println (str [1 "a"]) (str (list "b")) (str {:a "c"}) (str [\x]))
(println (str #{"s"}) (str (seq [1 2])) (str (cons "d" nil)) (str [nil :k 'sym]))
(println (str "x" ["y" \z] 1) (format "%s" ["w"]) (str []) (str {}))

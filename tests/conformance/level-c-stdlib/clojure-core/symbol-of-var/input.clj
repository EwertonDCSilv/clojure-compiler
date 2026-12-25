;; `symbol` of a Var gives its qualified name, as Clojure 1.10+ converts a Var
;; (#1289); strings, keywords and symbols convert as before.

(def x 1)
(def ^:dynamic *depth* 0)
(println (symbol #'x) (symbol #'*depth*) (symbol (var clojure.core/inc)))
(println (= 'user/x (symbol #'x)) (namespace (symbol #'x)) (name (symbol #'x)))
(println (symbol "a/b") (symbol :k/v) (symbol 's) (symbol "ns" "n"))

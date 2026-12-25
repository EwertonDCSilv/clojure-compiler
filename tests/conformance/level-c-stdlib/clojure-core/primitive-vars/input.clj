(ns c.primitive-vars)

;; Core primitives have Vars, and the coercions schema resolves exist (#1355).
(println (resolve 'double) (resolve 'inc) (resolve 'clojure.core/inc) (resolve '+))
(println (fn? @(resolve 'double)) (@(resolve 'inc) 41) (@(resolve '+) 1 2 3) (@#'inc 1))
(println (= (resolve 'inc) #'inc) (var? #'inc) (identical? #'inc (resolve 'inc)))
(println (resolve 'frequencies) (resolve 'no-such-thing))
(println (float 1) (float 2.5) (try (float ##-Inf) (catch IllegalArgumentException e (.getMessage e))) (try (float 1e300) (catch IllegalArgumentException e (.getMessage e))))
(println (vec (longs (long-array [1 2]))) (vec (chars (char-array "ab"))) (vec (shorts (short-array [3]))))
(println (some? (resolve 'float)) (some? (resolve 'doubles)) (some? (resolve 'floats)) (some? (resolve 'longs)) (some? (resolve 'ints)) (some? (resolve 'shorts)) (some? (resolve 'chars)) (some? (resolve 'booleans)))

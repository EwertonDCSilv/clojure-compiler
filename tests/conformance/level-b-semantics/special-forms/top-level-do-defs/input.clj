;; A top-level `do` compiles each of its forms as a top-level form, in order,
;; so a `def` inside it is allowed and visible to the forms that follow (#967).
(do (def a 1) (defn f [] a))

(defmacro two [n] `(do (def ~n 2) (println '~n ~n)))
(two b)

(do (do (def c 3)) (defn g [x] (+ x c)))

(defmacro deftwice [n v]
  `(do (defn ~n [] ~v)
       (def ~(symbol (str (name n) "-value")) (~n))))
(deftwice h 4)

(do)
(do (println "side effect") (def d (inc a)))

;; A helper defined inside a top-level `do` is available to later macros.
(do (defn helper [x] (list 'quote (reverse x))))
(defmacro reversed [& xs] (helper xs))

(do (defprotocol Twice (twice [x]))
    (extend-protocol Twice Long (twice [x] (* 2 x))))

(println (f) b c (g 10) (h) h-value d (reversed 1 2 3) (twice 21))

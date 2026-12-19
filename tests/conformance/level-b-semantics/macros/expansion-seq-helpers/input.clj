(ns macros.expansion-seq-helpers)

;; Each macro calls seq?, partition, zipmap, nnext or nthnext while it expands,
;; in the build-time interpreter, and quotes the result (#968).

(defmacro call-shape
  "Like clojure.test's is: whether the argument form is a call."
  [form]
  (if (seq? form) [:call (list 'quote (first form))] [:value form]))

(defmacro seq-tests []
  (list 'quote
        [(seq? '(a b)) (seq? '()) (seq? [1]) (seq? nil) (seq? (seq [1 2]))
         (seq? (cons 0 [1])) (clojure.core/seq? '(x))]))

(defmacro partitions []
  (list 'quote
        [(partition 2 [1 2 3 4]) (partition 2 [1 2 3]) (partition 2 1 [1 2 3])
         (partition 3 2 [1 2 3 4 5 6 7]) (partition 3 3 [:p] [1 2 3 4])
         (partition 2 []) (clojure.core/partition 1 '(a b))]))

(defmacro maps-and-tails []
  (list 'quote
        [(zipmap [:a :b :c] [1 2]) (zipmap [] [1]) (zipmap [:k :k] [1 2])
         (nnext [1 2 3]) (nnext [1 2]) (nthnext [1 2 3] 2) (nthnext [1 2] 0)
         (nthnext [1 2] 5) (clojure.core/nthnext '(a b c) 1)]))

(defmacro template
  "clojure.template's do-template, the shape behind clojure.test's are."
  [argv expr & values]
  (cons 'do (map (fn [args] (list 'println (list 'quote (zipmap argv args)) expr))
                 (partition (count argv) values))))

(println (call-shape (inc 1)) (call-shape 7))
(println (seq-tests))
(println (partitions))
(println (maps-and-tails))
(template [x y] (+ 1 2) 1 2 3 4)

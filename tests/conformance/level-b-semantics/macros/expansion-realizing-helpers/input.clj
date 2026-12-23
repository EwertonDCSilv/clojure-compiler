(ns macros.expansion-realizing-helpers)

;; Each macro realizes or chunks a sequence with doall, dorun, partition or
;; partition-all while it expands, in the build-time interpreter, and quotes
;; the result, as failjure's attempt-all and tools.macro do (#922).

(defmacro realized []
  (list 'quote
        [(doall (map inc [1 2])) (doall 1 (map inc [1 2 3])) (doall nil) (dorun (map inc [1 2]))
         (dorun 1 [1 2]) (clojure.core/doall '(a b)) (clojure.core/dorun [])]))

(defmacro chunked []
  (list 'quote
        [(partition 2 [1 2 3 4]) (partition 2 [1 2 3]) (partition 2 1 [1 2 3]) (partition 3 3 [:p] [1 2 3 4])
         (partition-all 2 [1 2 3]) (partition-all 2 []) (partition-all 3 2 [1 2 3 4 5 6])
         (partition-all 1 '(a b)) (partition-all 4 [1 2]) (clojure.core/partition-all 2 1 [1 2 3])]))

(defmacro attempt-all
  "The shape of failjure's attempt-all: bindings read in pairs."
  [bindings & body]
  (reduce (fn [acc [binding value]] (list 'let [binding value] acc))
          (cons 'do body)
          (reverse (partition 2 bindings))))

(println (realized))
(println (chunked))
(println (attempt-all [a 1 b (inc a)] (+ a b)))

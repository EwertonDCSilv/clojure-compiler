(ns macros.expansion-eval-resolve)

;; Conditional compilation, as clojure.data.priority-map's compile-if does:
;; the macro evaluates its test with eval, or resolves a symbol, while it
;; expands, in the build-time interpreter (#874).

(defmacro compile-if [test then else]
  (if (eval test) then else))

(defmacro has? [s] (if (resolve s) :sim :nao))

(defmacro evaluated []
  (list 'quote
        [(eval '(+ 1 2)) (eval 7) (eval '[1 (inc 1)]) (eval '(let [x 2] (* x x)))
         (eval (list 'str "a" 1)) (eval '(if (seq []) :cheio :vazio)) (eval nil)
         (clojure.core/eval '(count {:a 1}))]))

(defmacro resolved []
  (list 'quote
        [(some? (resolve 'inc)) (resolve 'no-such-var-anywhere) (some? (resolve 'clojure.core/map))
         (resolve 'clojure.core/no-such-var) (some? (clojure.core/resolve 'first))]))

(println (compile-if (resolve 'clojure.core/inc) :novo :antigo))
(println (compile-if (resolve 'clojure.core/no-such-function) :novo :antigo))
(println (compile-if (= 3 (+ 1 2)) "soma" "outra"))
(println (has? clojure.core/inc) (has? clojure.core/missing-fn))
(println (evaluated))
(println (resolved))

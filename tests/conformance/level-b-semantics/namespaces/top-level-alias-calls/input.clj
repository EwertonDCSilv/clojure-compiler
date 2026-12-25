(ns app.main
  (:require lib.util))

;; A top-level alias call names a namespace for the forms after it, in code
;; and in macro bodies, as clojure.spec.alpha does with c/and (#1255).
(alias 'c 'clojure.core)
(alias 'u 'lib.util)

(defmacro both [x]
  (c/and x (c/list 'c/inc x)))

(defmacro doubled [x]
  (c/when (c/number? x) (u/twice x)))

(println (c/inc 1) (both 2) (c/when true 3) (doubled 4) (u/twice 5))
(println (c/let [v (c/vec (c/range 3))] (c/count v)) ::u/k)
